//! Starts the browser program and talks to it. It runs as somebody without any rights, so
//! it cannot touch the files in `/data` or the hardware, except for the graphics card.

mod pipe;

use std::cell::Cell;
use std::collections::VecDeque;
use std::fs::{Permissions, create_dir_all, set_permissions};
use std::io::{self, ErrorKind};
use std::os::fd::OwnedFd;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;

use rustix::mount::{MountFlags, mount};
use rustix::net::{AddressFamily, SocketFlags, SocketType, socketpair};

use super::gpu::pictures::Shelf;
use crate::web::protocol::{News, Order, Picture};
use crate::web::{Page, PictureId, Web};
use pipe::{Pipe, Received};

/// Not part of the kernel image, but of an own one that is loaded together with it.
const PROGRAM: &str = "/usr/lib/browser/browser";
/// Any number that is not 0.
const USER: u32 = 1000;
/// It needs three, and three more while the size changes.
const MOST_PICTURES: usize = 12;
const LARGEST: u32 = 16384;

pub struct LinuxWeb {
    /// Where the pictures go. Nothing without a graphics card.
    shelf: Option<Shelf>,
    count: Cell<u32>,
}

impl LinuxWeb {
    pub fn new(shelf: Option<Shelf>) -> Self {
        let flags = MountFlags::NOSUID | MountFlags::NODEV;
        // For its temporary files and for memory that its threads share.
        for folder in ["/tmp", "/dev/shm"] {
            let mounted = create_dir_all(folder)
                .and_then(|()| Ok(mount("tmpfs", folder, "tmpfs", flags, c"mode=1777")?));
            if let Err(error) = mounted {
                println!("gui: cannot use {folder}: {error}");
            }
        }
        Self { shelf, count: Cell::new(0) }
    }

    fn start(&self, shelf: &Shelf) -> io::Result<LinuxPage> {
        for entry in std::fs::read_dir("/dev/dri")?.flatten() {
            // These can draw, but not decide what is on the screen.
            if entry.file_name().to_string_lossy().starts_with("renderD") {
                set_permissions(entry.path(), Permissions::from_mode(0o666))?;
            }
        }
        let flags = SocketFlags::CLOEXEC;
        let (ours, theirs) = socketpair(AddressFamily::UNIX, SocketType::SEQPACKET, flags, None)?;
        let child = Command::new(PROGRAM)
            .env_clear()
            .env("LD_LIBRARY_PATH", "/usr/lib/browser:/usr/lib")
            .env("MESA_LOADER_DRIVER_OVERRIDE", "zink")
            .envs(["HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"].map(|name| (name, "/tmp")))
            .current_dir("/tmp")
            .stdin(Stdio::from(theirs))
            .uid(USER)
            .gid(USER)
            .spawn()?;
        self.count.set(self.count.get() + 1);
        Ok(LinuxPage {
            number: self.count.get(),
            child: Some(child),
            pipe: Pipe(ours),
            waiting: VecDeque::new(),
            shelf: shelf.clone(),
            pictures: Vec::new(),
        })
    }
}

impl Web for LinuxWeb {
    fn open(&self) -> Result<Box<dyn Page>, String> {
        let shelf = self.shelf.as_ref().ok_or("Web pages need a graphics card.")?;
        if !Path::new(PROGRAM).exists() {
            return Err("The browser is not part of this image.".into());
        }
        match self.start(shelf) {
            Ok(page) => Ok(Box::new(page)),
            Err(error) => Err(format!("Cannot start the browser: {error}")),
        }
    }
}

struct LinuxPage {
    number: u32,
    child: Option<Child>,
    pipe: Pipe,
    /// Orders that there was no room for yet, because the program is busy.
    waiting: VecDeque<Order>,
    shelf: Shelf,
    /// The numbers of those that exist.
    pictures: Vec<u32>,
}

impl LinuxPage {
    fn send_waiting(&mut self) {
        while let Some(order) = self.waiting.front() {
            match self.pipe.send(&order.to_text(), None) {
                Err(error) if error.kind() == ErrorKind::WouldBlock => return,
                // If it has ended, `news` will find out.
                _ => self.waiting.pop_front(),
            };
        }
    }

    fn id(&self, number: u32) -> PictureId {
        (self.number, number)
    }

    /// The program could be taken over by a page, so do not trust it.
    fn add(&mut self, picture: Picture, memory: OwnedFd) {
        let Picture { number, width, height, stride, offset, .. } = picture;
        let end = u64::from(stride) * u64::from(height) + u64::from(offset);
        let size = rustix::fs::seek(&memory, rustix::fs::SeekFrom::End(0)).unwrap_or(0);
        let sizes = 1..=LARGEST;
        let fits = sizes.contains(&width) && sizes.contains(&height);
        let is_new = !self.pictures.contains(&number) && self.pictures.len() < MOST_PICTURES;
        if fits && is_new && stride >= width * 4 && end <= size {
            self.pictures.push(number);
            self.shelf.borrow_mut().new.push((self.id(number), picture, memory));
        } else {
            println!("gui: cannot use a picture of the browser: {picture:?}, {size} bytes");
        }
    }
}

impl Page for LinuxPage {
    fn number(&self) -> u32 {
        self.number
    }

    fn order(&mut self, order: Order) {
        // While it is busy, only where the mouse is now matters.
        if let (Order::Move(..), Some(Order::Move(..))) = (&order, self.waiting.back()) {
            self.waiting.pop_back();
        }
        self.waiting.push_back(order);
        self.send_waiting();
    }

    fn news(&mut self) -> Result<Option<News>, String> {
        self.send_waiting();
        match self.pipe.receive() {
            Received::Message(text, memory) => {
                let news = News::parse(&text);
                match (&news, memory) {
                    (Some(News::Picture(picture)), Some(memory)) => self.add(*picture, memory),
                    (Some(News::Gone(number)), _) => {
                        self.pictures.retain(|existing| existing != number);
                        self.shelf.borrow_mut().gone.push(self.id(*number));
                    }
                    _ => {}
                }
                // One that makes no sense must not look like the last one.
                Ok(news.or(Some(News::Link(String::new()))))
            }
            Received::Nothing => Ok(None),
            Received::Closed => Err("The page crashed.".into()),
        }
    }
}

impl Drop for LinuxPage {
    fn drop(&mut self) {
        let ids = self.pictures.iter().map(|&number| self.id(number));
        self.shelf.borrow_mut().gone.extend(ids);
        if let Some(mut child) = self.child.take() {
            // Until all its memory is free takes longer than a frame.
            thread::spawn(move || {
                let _ = child.kill();
                let _ = child.wait();
            });
        }
    }
}
