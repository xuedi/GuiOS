//! Everything that talks to Linux. The rest of the app only sees this interface:
//! a canvas to show, events to react to and some facts about the machine.

mod card;
mod clock;
mod cpu_screen;
mod disk;
mod files;
mod gpu;
mod gpu_screen;
mod input;
mod keyboard;
mod known;
mod machine;
mod messages;
mod network;
mod ping;
mod screen;
mod screenshot;
mod system;
mod watcher;
mod web;

use std::io;
use std::rc::Rc;

use rustix::mount::{MountFlags, mount};

use crate::activity::Activities;
use crate::canvas::Canvas;
use crate::event::Event;
use crate::files::Files;
use crate::machine::Machine;
use crate::resources::{Memory, Usage};
use crate::web::Web;
use disk::Disk;
use input::Input;
use network::NetworkMeter;
use screen::Screen;
use screenshot::Screenshots;
use system::CpuMeter;
use watcher::Watcher;
use web::LinuxWeb;

pub struct Platform {
    screen: Screen,
    input: Input,
    disk: Disk,
    cpu: CpuMeter,
    network: NetworkMeter,
    watcher: Watcher,
    screenshots: Screenshots,
}

impl Platform {
    pub fn open() -> io::Result<Self> {
        // Lets the kernel create the device files, such as /dev/dri/card0.
        mount("devtmpfs", "/dev", "devtmpfs", MountFlags::empty(), None)?;
        // Where the kernel reports how busy the CPU is.
        mount("proc", "/proc", "proc", MountFlags::empty(), None)?;
        // Where the graphics driver looks for the card.
        mount("sysfs", "/sys", "sysfs", MountFlags::empty(), None)?;

        let screen = Screen::open()?;
        let (width, height) = screen.size();
        let input = Input::open(width, height)?;
        let (cpu, network) = (CpuMeter::new()?, NetworkMeter::new());
        Ok(Self {
            screen,
            input,
            disk: Disk::open(),
            cpu,
            network,
            watcher: Watcher::new(),
            screenshots: Screenshots::default(),
        })
    }

    pub fn size(&self) -> (i32, i32) {
        self.screen.size()
    }

    pub fn memory(&self) -> Memory {
        system::memory()
    }

    pub fn linux_version(&self) -> String {
        system::linux_version()
    }

    /// How busy the machine was since the last call.
    pub fn usage(&mut self) -> io::Result<Usage> {
        Ok(Usage {
            cpu: self.cpu.usage()?,
            gpu: self.screen.gpu_usage(),
            memory: system::memory(),
            network: self.network.traffic(),
        })
    }

    /// Notes what Linux did by itself since the last call, and which screenshots are saved.
    pub fn watch(&mut self, activities: &Activities) -> io::Result<()> {
        self.screenshots.update(activities);
        self.watcher.update(activities)
    }

    /// Turn the machine off. Only returns if that fails.
    pub fn power_off(&mut self) -> io::Result<()> {
        self.screenshots.finish();
        if let Err(error) = self.disk.close() {
            println!("gui: cannot close the disk: {error}");
        }
        system::power_off()
    }

    pub fn files(&self) -> Rc<dyn Files> {
        Rc::new(files::LinuxFiles { changeable: disk::FOLDER.into() })
    }

    pub fn machine(&self) -> Rc<dyn Machine> {
        Rc::new(machine::LinuxMachine)
    }

    /// Only call it once.
    pub fn web(&self) -> Rc<dyn Web> {
        Rc::new(LinuxWeb::new(self.screen.shelf()))
    }

    /// A file that was saved, maybe before the machine was last turned off.
    pub fn load(&self, name: &str) -> io::Result<Option<Vec<u8>>> {
        self.disk.read(name)
    }

    /// Returns once the file is safely on the disk. Without a disk it does nothing.
    pub fn save(&self, name: &str, data: &[u8]) -> io::Result<()> {
        self.disk.write(name, data)
    }

    /// Put what was drawn on the canvas on the screen.
    pub fn show(&mut self, canvas: &mut Canvas) -> io::Result<()> {
        self.screen.show(canvas)
    }

    /// Save the frame that was shown last, in the background. Does nothing while the one
    /// before is still being saved.
    pub fn take_screenshot(&mut self, canvas: &Canvas) {
        if !self.screenshots.is_busy() {
            let width = self.size().0 as usize;
            let pixels = self.screen.capture(canvas);
            self.screenshots.start(self.disk.folder(), width, pixels);
        }
    }

    /// All input since the last call. Does not wait for any.
    pub fn events(&mut self) -> io::Result<Vec<Event>> {
        self.input.events()
    }
}
