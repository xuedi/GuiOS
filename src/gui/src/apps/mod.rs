//! Everything that has a window, one app per file. To add one: write a file with an `App`
//! and list it in `ALL`, which is also what the menu shows.

mod browser;
mod config;
mod editor;
mod logs;
mod playground;
mod terminal;
mod web;

use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::activity::Activities;
use crate::event::Key;
use crate::files::Files;
use crate::icons::{self, Icon};
use crate::machine::Machine;
use crate::recent::Recent;
use crate::settings::{Change, Settings};
use crate::web::Web;
pub use editor::Editor;

/// What an app can work with, besides its window.
#[derive(Clone)]
pub struct World {
    pub files: Rc<dyn Files>,
    pub machine: Rc<dyn Machine>,
    pub web: Rc<dyn Web>,
    /// For what the user should know about.
    pub activities: Activities,
    /// The files that were opened last.
    pub recent: Recent,
}

/// Something an app wants to happen outside of its window.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    PowerOff,
    /// Save what is on the screen as a picture.
    Screenshot,
    /// Show the window with all settings.
    OpenConfig,
    /// Show an empty editor.
    NewFile,
    /// Show the file with this path and text in an editor.
    Edit(PathBuf, String),
    /// Change a setting.
    Set(Change),
    /// Close the window of this app, even if something is not saved.
    Close,
}

/// How things are while an app draws or gets a key.
pub struct Now<'a> {
    /// With the current value of each one.
    pub settings: &'a Settings,
    /// Whether this window gets the keys.
    pub active: bool,
    /// It just became active, so a text field may want the keys now.
    pub activated: bool,
}

pub trait App {
    /// For the title bar of its window.
    fn title(&self) -> String;
    /// For its entry in the top bar.
    fn short_title(&self) -> String {
        self.title()
    }
    /// How large its window is at first.
    fn size(&self) -> [f32; 2] {
        [640.0, 420.0]
    }
    fn resizable(&self) -> bool {
        true
    }
    /// The content of its window.
    fn show(&mut self, ui: &mut egui::Ui, now: &Now) -> Option<Action>;
    /// Keys that are not meant for a text field, while its window is the active one.
    fn key(&mut self, _key: Key, _now: &Now) -> Option<Action> {
        None
    }

    /// Once per frame, also while it is minimized: look for what happened in the background.
    /// Returns whether it has to be drawn again.
    fn update(&mut self, _visible: bool) -> bool {
        false
    }

    /// The file it shows, if any.
    fn file(&self) -> Option<&Path> {
        None
    }
    /// Show this file instead. Returns false if it cannot or would lose something.
    fn load(&mut self, _path: &Path, _text: &str) -> bool {
        false
    }
    /// Whether closing it now would lose something.
    fn is_unsaved(&self) -> bool {
        false
    }
    /// Somebody wants to close it although something is not saved: ask what to do.
    fn ask(&mut self) {}
}

pub struct Kind {
    pub name: &'static str,
    /// In the menu and the top bar.
    pub icon: Icon,
    /// Whether there can be only one window of it.
    pub single: bool,
    pub new: fn(&World) -> Box<dyn App>,
}

pub const CONFIG: Kind = Kind {
    name: "Config",
    icon: icons::CONFIG,
    single: true,
    new: |_| Box::new(config::Config::default()),
};
pub const EDITOR: Kind = Kind {
    name: "Editor",
    icon: icons::EDITOR,
    single: false,
    new: |world| Box::new(Editor::new(world, None, String::new())),
};
pub const TERMINAL: Kind = Kind {
    name: "Terminal",
    icon: icons::TERMINAL,
    single: false,
    new: |world| Box::new(terminal::Terminal::new(world)),
};

/// In the order of the menu.
pub const ALL: &[Kind] = &[
    CONFIG,
    Kind {
        name: "Files",
        icon: icons::FOLDER,
        single: false,
        new: |world| Box::new(browser::Browser::new(world.files.clone())),
    },
    EDITOR,
    TERMINAL,
    Kind {
        name: "Web",
        icon: icons::WEB,
        single: false,
        new: |world| Box::new(web::Browser::new(&world.web, &world.activities)),
    },
    Kind {
        name: "Logs",
        icon: icons::LOGS,
        single: true,
        new: |world| Box::new(logs::Logs::new(world.activities.clone())),
    },
    Kind {
        name: "Playground",
        icon: icons::PLAYGROUND,
        single: true,
        new: |_| Box::new(playground::Playground),
    },
];

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::{files, machine, web};

    pub fn world() -> World {
        World {
            files: Rc::new(files::tests::Example),
            machine: Rc::new(machine::tests::Example),
            web: Rc::new(web::tests::Example::default()),
            activities: Activities::default(),
            recent: Recent::default(),
        }
    }
}
