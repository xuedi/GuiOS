//! The web browser: buttons, an address field and the page. Another program draws the page
//! and gets the mouse and the keys that are meant for it, see `web`.

mod input;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use egui::{Align2, Sense, TextStyle, Ui, vec2};

use super::{Action, App, Now};
use crate::activity::{Activities, Topic};
use crate::event::Key;
use crate::icons::{self, Icon};
use crate::ui::{Special, special};
use crate::web::protocol::{News, Order};
use crate::web::{Page, PictureId, Web, address};
use input::Mouse;

/// How many news to look at per frame, so that a page cannot stop everything else.
const MOST_NEWS: usize = 200;
/// Letters of the title that fit into the top bar.
const SHORT: usize = 20;

pub struct Browser {
    web: Rc<dyn Web>,
    activities: Activities,
    /// Or why there is none.
    page: Result<Box<dyn Page>, String>,
    /// What is in the address field.
    text: String,
    /// The field gets the keys, so the page must not change its text.
    editing: bool,
    /// Select the whole text once the mouse button is up.
    select: bool,
    /// The address of the page. Empty until there is one.
    address: String,
    title: String,
    /// Where the link under the mouse leads.
    link: String,
    loading: bool,
    can_go_back: bool,
    can_go_forward: bool,

    /// Which picture is the page at the moment, and which one was it before. That one may
    /// still be on its way to the screen, so it is only given back with the next one.
    picture: Option<PictureId>,
    before: Option<u32>,
    /// Width, height and scale that the page knows about.
    size: Option<(u32, u32, f32)>,
    visible: bool,
    mouse: Mouse,
}

impl Browser {
    pub fn new(web: &Rc<dyn Web>, activities: &Activities) -> Self {
        let page = web.open();
        if page.is_ok() {
            let long = "Web: started the browser program for a new window";
            activities.add(Topic::Web, icons::WEB, "Browser started", long);
        }
        Self {
            web: web.clone(),
            activities: activities.clone(),
            page,
            text: String::new(),
            editing: false,
            select: false,
            address: String::new(),
            title: String::new(),
            link: String::new(),
            loading: false,
            can_go_back: false,
            can_go_forward: false,
            picture: None,
            before: None,
            size: None,
            visible: true,
            mouse: Mouse::default(),
        }
    }

    fn order(&mut self, order: Order) {
        if let Ok(page) = &mut self.page {
            page.order(order);
        }
    }

    fn go(&mut self, address: String) {
        if self.page.is_err() {
            // It crashed, so start again.
            let size = self.size;
            *self = Self::new(&self.web, &self.activities);
            self.size = size;
            if let Some((width, height, scale)) = self.size {
                self.order(Order::Size(width, height, scale));
            }
        }
        self.text.clone_from(&address);
        self.address.clone_from(&address);
        self.loading = true;
        self.order(Order::Load(address));
    }

    fn learn(&mut self, news: News) {
        match news {
            // The empty page that it starts with.
            News::Address(address) if address == "about:blank" && self.address.is_empty() => {}
            News::Address(address) => {
                if !self.editing {
                    self.text.clone_from(&address);
                }
                self.address = address;
            }
            News::Title(title) => self.title = title,
            News::Loading(loading) => self.loading = loading && !self.address.is_empty(),
            News::History(back, forward) => {
                (self.can_go_back, self.can_go_forward) = (back, forward);
            }
            News::Link(address) => self.link = address,
            News::Frame(number) => {
                let page = self.page.as_ref().map_or(0, |page| page.number());
                let last = self.picture.replace((page, number));
                let unused = std::mem::replace(&mut self.before, last.map(|(_, number)| number));
                if let Some(unused) = unused {
                    self.order(Order::Free(unused));
                }
            }
            // These are only for the painter.
            News::Picture(_) | News::Gone(_) => {}
        }
    }

    fn show_buttons(&mut self, ui: &mut Ui, now: &Now) {
        ui.horizontal(|ui| {
            let mut button = |icon: Icon, name, enabled| {
                ui.add_enabled(enabled, egui::Button::new(icon.to_string())).on_hover_text(name)
            };
            if button(icons::BACK, "Back", self.can_go_back).clicked() {
                self.order(Order::Back);
            }
            if button(icons::FORWARD, "Forward", self.can_go_forward).clicked() {
                self.order(Order::Forward);
            }
            if button(icons::RELOAD, "Reload", !self.address.is_empty()).clicked() {
                match self.page {
                    Ok(_) => self.order(Order::Reload),
                    Err(_) => self.go(self.address.clone()),
                }
            }
            self.show_field(ui, now);
        });
    }

    fn show_field(&mut self, ui: &mut Ui, now: &Now) {
        let field = egui::TextEdit::singleline(&mut self.text)
            .hint_text("Address or search")
            .desired_width(f32::INFINITY);
        let mut output = field.show(ui);
        let response = &output.response;
        if now.activated && self.address.is_empty() {
            response.request_focus();
        }
        let is_done = response.lost_focus();
        let (enter, down) =
            ui.input(|input| (input.key_pressed(egui::Key::Enter), input.pointer.primary_down()));
        self.editing = response.has_focus();
        self.select |= response.gained_focus();
        if self.select && !down {
            self.select = false;
            if output.cursor_range.is_none_or(|range| range.is_empty()) {
                let end = egui::text::CCursor::new(self.text.chars().count());
                let all = egui::text::CCursorRange::two(egui::text::CCursor::default(), end);
                output.state.cursor.set_char_range(Some(all));
                output.state.store(ui.ctx(), response.id);
                ui.request_repaint();
            }
        }
        if is_done {
            match address(&self.text) {
                Some(address) if enter => self.go(address),
                // Not wanted after all.
                _ => self.text.clone_from(&self.address),
            }
        }
    }

    fn show_page(&mut self, ui: &mut Ui, now: &Now) {
        let (rect, response) = ui
            .allocate_exact_size(ui.available_size().max(vec2(1.0, 1.0)), Sense::click_and_drag());
        let rect = rect.round();
        let scale = now.settings.scale.unwrap_or(1.0);
        // The same as in `Canvas::picture`.
        let pixels = |length: f32| (length * scale).round().max(1.0) as u32;
        let size = (pixels(rect.width()), pixels(rect.height()), scale);
        if self.size != Some(size) {
            self.size = Some(size);
            self.order(Order::Size(size.0, size.1, size.2));
        }
        if let Err(problem) = &self.page {
            let (font, color) = (TextStyle::Body.resolve(ui.style()), ui.visuals().text_color());
            ui.painter().text(rect.center(), Align2::CENTER_CENTER, problem, font, color);
            return;
        }
        if self.address.is_empty() {
            return;
        }
        if let Some(picture) = self.picture {
            special(ui, rect, Special::Picture(picture));
        }
        for order in self.mouse.orders(ui, &response, rect, scale) {
            self.order(order);
        }
        if self.loading {
            show_note(ui, rect, "Loading...");
        } else if !self.link.is_empty() {
            show_note(ui, rect, &self.link);
        }
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if self.page.is_ok() {
            let long = "Web: ended the browser program, its memory is free again";
            self.activities.add(Topic::Web, icons::WEB, "Browser ended", long);
        }
    }
}

/// In the bottom left corner of the page.
fn show_note(ui: &Ui, page: egui::Rect, text: &str) {
    let color = ui.visuals().text_color();
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.into(),
        TextStyle::Small.resolve(ui.style()),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width((page.width() - 12.0).max(0.0));
    let text = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let size = text.size() + vec2(12.0, 6.0);
    let area = egui::Rect::from_min_size(page.left_bottom() - vec2(0.0, size.y), size);
    ui.painter().rect_filled(area, 0.0, ui.visuals().window_fill);
    ui.painter().galley(area.min + vec2(6.0, 3.0), text, color);
}

impl App for Browser {
    fn title(&self) -> String {
        if self.title.is_empty() { "Web".into() } else { self.title.clone() }
    }

    fn short_title(&self) -> String {
        let title = self.title();
        if title.chars().count() <= SHORT {
            return title;
        }
        title.chars().take(SHORT - 2).chain("..".chars()).collect()
    }

    fn size(&self) -> [f32; 2] {
        [1100.0, 760.0]
    }

    fn show(&mut self, ui: &mut Ui, now: &Now) -> Option<Action> {
        self.show_buttons(ui, now);
        self.show_page(ui, now);
        None
    }

    fn key(&mut self, key: Key, _: &Now) -> Option<Action> {
        if let Some(name) = input::name(key)
            && !self.address.is_empty()
        {
            self.order(Order::Key(name));
        }
        None
    }

    fn update(&mut self, visible: bool) -> bool {
        if self.visible != visible {
            self.visible = visible;
            self.order(Order::Visible(visible));
        }
        let mut changed = false;
        for _ in 0..MOST_NEWS {
            let Ok(page) = &mut self.page else { break };
            match page.news() {
                Ok(Some(news)) => self.learn(news),
                Ok(None) => break,
                Err(problem) => {
                    let host = self.address.split('/').nth(2).unwrap_or(&self.address);
                    let long = format!("Web: the page from {host} crashed, {problem}");
                    self.activities.add_problem(Topic::Web, icons::PROBLEM, "Page crashed", long);
                    self.page = Err(problem);
                    (self.picture, self.before, self.loading) = (None, None, false);
                    (self.can_go_back, self.can_go_forward) = (false, false);
                }
            }
            changed = true;
        }
        changed && visible
    }
}
