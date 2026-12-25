//! The browser: shows web pages with the engine Servo. GuiOS starts one for each browser
//! window. It has no window of its own: it gets orders and mouse and keyboard input through
//! its standard input, and sends back pictures and news about the page.

#[path = "../../gui/src/platform/web/pipe.rs"]
mod pipe;
#[path = "../../gui/src/web/protocol.rs"]
#[allow(dead_code)] // Each side only reads what the other one writes.
mod protocol;
mod surface;

use std::cell::{Cell, RefCell};
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::process::exit;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use dpi::PhysicalSize;
use euclid::Scale;
use rustix::event::{EventfdFlags, PollFd, PollFlags, Timespec, eventfd, poll};
use servo::{
    CreateNewWebViewRequest, DevicePoint, EventLoopWaker, InputEvent, Key, KeyState, KeyboardEvent,
    LoadStatus, MouseButton, MouseButtonAction, MouseButtonEvent, MouseLeftViewportEvent,
    MouseMoveEvent, NavigationRequest, RenderingContext, Servo, ServoBuilder, WebView,
    WebViewBuilder, WebViewDelegate, WheelDelta, WheelEvent, WheelMode,
};
use url::Url;

use pipe::{Pipe, Received};
use protocol::{News, Order};
use surface::Surface;

/// How far one step of the mouse wheel goes, in the pixels of the page.
const STEP: f32 = 90.0;
/// Servo tells when there is something to do; this is only to be safe.
const PATIENCE: Duration = Duration::from_millis(100);

/// Lets other threads of Servo end the waiting of the main loop.
#[derive(Clone)]
struct Waker(Arc<OwnedFd>);

impl EventLoopWaker for Waker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {
        let _ = rustix::io::write(&*self.0, &1u64.to_ne_bytes());
    }
}

/// Everything that Servo wants to tell about the page.
struct Page {
    pipe: Pipe,
    /// Something changed since the last picture.
    changed: Cell<bool>,
    /// Views for new windows, only to learn their address.
    popups: RefCell<Vec<WebView>>,
    /// The empty page at the beginning is complete. Anything loaded before that gets lost.
    ready: Cell<bool>,
    /// The page in this window should show this address instead.
    wanted: RefCell<Option<Url>>,
}

impl Page {
    fn tell(&self, news: News) {
        self.send(&news, None);
    }

    /// Waits if there is too much that GuiOS has not read yet.
    fn send(&self, news: &News, memory: Option<BorrowedFd<'_>>) {
        while let Err(error) = self.pipe.send(&news.to_text(), memory) {
            if error.kind() != io::ErrorKind::WouldBlock {
                // GuiOS closed the window.
                exit(0);
            }
            let _ = poll(&mut [PollFd::new(&self.pipe, PollFlags::OUT)], None);
        }
    }
}

struct Delegate(Rc<Page>, Rc<Surface>);

impl WebViewDelegate for Delegate {
    fn notify_new_frame_ready(&self, _: WebView) {
        self.0.changed.set(true);
    }

    fn notify_url_changed(&self, _: WebView, address: Url) {
        self.0.tell(News::Address(address.into()));
    }

    fn notify_page_title_changed(&self, _: WebView, title: Option<String>) {
        self.0.tell(News::Title(title.unwrap_or_default().replace('\n', " ")));
    }

    fn notify_status_text_changed(&self, _: WebView, status: Option<String>) {
        self.0.tell(News::Link(status.unwrap_or_default()));
    }

    fn notify_load_status_changed(&self, _: WebView, status: LoadStatus) {
        if status == LoadStatus::Complete {
            self.0.ready.set(true);
        }
        self.0.tell(News::Loading(status != LoadStatus::Complete));
    }

    fn notify_history_changed(&self, _: WebView, entries: Vec<Url>, current: usize) {
        // The first one is the empty page that it starts with.
        let is_page = |entry: &Url| entry.as_str() != "about:blank";
        let back = current.checked_sub(1).is_some_and(|before| is_page(&entries[before]));
        self.0.tell(News::History(back, current + 1 < entries.len()));
    }

    /// There is only one page per window, so it shows what wanted to have a new one.
    fn request_create_new(&self, _: WebView, request: CreateNewWebViewRequest) {
        let delegate = Rc::new(Popup(self.0.clone()));
        let popup = request.builder(self.1.clone()).delegate(delegate).build();
        self.0.popups.borrow_mut().push(popup);
    }

    fn notify_crashed(&self, _: WebView, reason: String, _: Option<String>) {
        println!("browser: the page crashed: {reason}");
        exit(1);
    }
}

struct Popup(Rc<Page>);

impl WebViewDelegate for Popup {
    fn request_navigation(&self, _: WebView, request: NavigationRequest) {
        *self.0.wanted.borrow_mut() = Some(request.url.clone());
        request.deny();
    }
}

struct Browser {
    page: Rc<Page>,
    surface: Rc<Surface>,
    servo: Servo,
    view: WebView,
    /// The size changed, so there have to be new pictures.
    resized: Cell<bool>,
}

fn main() {
    if let Err(error) = run() {
        println!("browser: {error}");
        exit(1);
    }
}

fn run() -> io::Result<()> {
    let pipe = Pipe(io::stdin().as_fd().try_clone_to_owned()?);
    let (size, scale) = first_size(&pipe)?;
    let waker = Waker(Arc::new(eventfd(0, EventfdFlags::NONBLOCK | EventfdFlags::CLOEXEC)?));
    rustls::crypto::aws_lc_rs::default_provider()
        .install_default()
        .map_err(|_| io::Error::other("no encryption"))?;

    let surface = Rc::new(Surface::new(size)?);
    let servo = ServoBuilder::default().event_loop_waker(Box::new(waker.clone())).build();
    let page = Rc::new(Page {
        pipe,
        changed: Cell::new(true),
        popups: RefCell::default(),
        ready: Cell::new(false),
        wanted: RefCell::default(),
    });
    let view = WebViewBuilder::new(&servo, surface.clone())
        .url(Url::parse("about:blank").expect("an address"))
        .hidpi_scale_factor(Scale::new(scale))
        .delegate(Rc::new(Delegate(page.clone(), surface.clone())))
        .build();
    view.set_focused(true);
    let browser = Browser { page, surface, servo, view, resized: Cell::new(true) };
    loop {
        browser.wait(&waker)?;
        browser.follow_orders()?;
        browser.servo.spin_event_loop();
        if browser.page.ready.get()
            && let Some(address) = browser.page.wanted.take()
        {
            browser.page.popups.borrow_mut().clear();
            browser.view.load(address);
        }
        browser.draw()?;
    }
}

/// Nothing works before it is clear how large the page is.
fn first_size(pipe: &Pipe) -> io::Result<(PhysicalSize<u32>, f32)> {
    loop {
        poll(&mut [PollFd::new(pipe, PollFlags::IN)], None)?;
        match pipe.receive() {
            Received::Message(text, _) => {
                if let Some(Order::Size(width, height, scale)) = Order::parse(&text) {
                    return Ok((PhysicalSize { width, height }, scale));
                }
            }
            Received::Nothing => {}
            Received::Closed => exit(0),
        }
    }
}

impl Browser {
    /// Until there is an order or Servo has something to do.
    fn wait(&self, waker: &Waker) -> io::Result<()> {
        let time = Timespec::try_from(PATIENCE).expect("a short time");
        let mut sources =
            [PollFd::new(&self.page.pipe, PollFlags::IN), PollFd::new(&*waker.0, PollFlags::IN)];
        match poll(&mut sources, Some(&time)) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
        let _ = rustix::io::read(&*waker.0, &mut [0; 8]);
        Ok(())
    }

    fn follow_orders(&self) -> io::Result<()> {
        // Resizing is slow, so only the last one counts.
        let mut size = None;
        loop {
            match self.page.pipe.receive() {
                Received::Message(text, _) => match Order::parse(&text) {
                    Some(Order::Size(width, height, scale)) => size = Some((width, height, scale)),
                    Some(order) => self.follow(order),
                    None => println!("browser: cannot understand {text}"),
                },
                Received::Nothing => break,
                Received::Closed => exit(0),
            }
        }
        if let Some((width, height, scale)) = size {
            self.view.set_hidpi_scale_factor(Scale::new(scale));
            self.view.resize(PhysicalSize { width, height });
            // In case Servo only does it later.
            self.surface.resize(PhysicalSize { width, height });
            self.resized.set(true);
            self.page.changed.set(true);
        }
        Ok(())
    }

    fn follow(&self, order: Order) {
        let view = &self.view;
        let point = |x: i32, y: i32| DevicePoint::new(x as f32, y as f32).into();
        let button = |action, x, y| {
            InputEvent::MouseButton(MouseButtonEvent::new(
                action,
                MouseButton::Primary,
                point(x, y),
            ))
        };
        match order {
            Order::Size(..) => {}
            Order::Load(address) => match Url::parse(&address) {
                Ok(address) => *self.page.wanted.borrow_mut() = Some(address),
                Err(error) => println!("browser: {address}: {error}"),
            },
            Order::Back if view.can_go_back() => {
                view.go_back(1);
            }
            Order::Forward if view.can_go_forward() => {
                view.go_forward(1);
            }
            Order::Back | Order::Forward => {}
            Order::Reload => view.reload(),
            Order::Move(x, y) => {
                view.notify_input_event(InputEvent::MouseMove(MouseMoveEvent::new(point(x, y))));
            }
            Order::Press(x, y) => {
                view.notify_input_event(button(MouseButtonAction::Down, x, y));
            }
            Order::Release(x, y) => {
                view.notify_input_event(button(MouseButtonAction::Up, x, y));
            }
            Order::Leave => {
                view.notify_input_event(InputEvent::MouseLeftViewport(
                    MouseLeftViewportEvent::default(),
                ));
            }
            Order::Scroll(x, y, steps) => {
                let y_delta = f64::from(steps * STEP * view.hidpi_scale_factor().get());
                let delta = WheelDelta { x: 0.0, y: y_delta, z: 0.0, mode: WheelMode::DeltaPixel };
                view.notify_input_event(InputEvent::Wheel(WheelEvent::new(
                    delta,
                    point(x, y),
                    Default::default(),
                )));
            }
            Order::Key(name) => {
                if let Ok(key) = Key::from_str(&name) {
                    for state in [KeyState::Down, KeyState::Up] {
                        view.notify_input_event(InputEvent::Keyboard(
                            KeyboardEvent::from_state_and_key(state, key.clone()),
                        ));
                    }
                }
            }
            Order::Visible(true) => view.show(),
            Order::Visible(false) => view.hide(),
            Order::Free(number) => self.surface.free(number),
        }
    }

    /// Draws a new picture if something changed. While GuiOS has not shown the last ones
    /// yet, this does nothing, so there are never more pictures than needed.
    fn draw(&self) -> io::Result<()> {
        if !self.page.changed.get() {
            return Ok(());
        }
        let _ = self.surface.make_current();
        let mut old = Vec::new();
        if self.resized.take() {
            let (gone, new) = self.surface.renew()?;
            for (picture, memory) in new {
                self.page.send(&News::Picture(picture), Some(memory.as_fd()));
            }
            old = gone;
        }
        if self.surface.is_free() {
            self.page.changed.set(false);
            self.view.paint();
            self.page.tell(News::Frame(self.surface.finish()));
        }
        for number in old {
            self.page.tell(News::Gone(number));
        }
        Ok(())
    }
}
