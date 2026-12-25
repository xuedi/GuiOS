//! Changes a text file. `bars.rs` has everything around the text.

mod bars;

use std::path::{Path, PathBuf};

use super::browser::Browser;
use super::{Action, App, Now, World};
use crate::files::reason;
use crate::ui;

/// New files end up here.
const FOLDER: &str = "/data";

pub struct Editor {
    world: World,
    /// A new file has none until it is saved.
    path: Option<PathBuf>,
    text: String,
    /// What is on the disk.
    saved: String,
    read_only: bool,
    /// What did not work.
    problem: Option<String>,
    /// What is typed as the name to save it under.
    naming: Option<String>,
    /// Somebody wants to close it or to turn GuiOS off although something is not saved.
    closing: bool,
    /// Shown instead of the text, to open another file.
    browser: Option<Browser>,
    /// The text or the name has to get the keys.
    focus: bool,
    /// Line and column of the cursor, from 1.
    cursor: (usize, usize),
}

impl Editor {
    /// For an existing file, or without a path for a new one.
    pub fn new(world: &World, path: Option<PathBuf>, text: String) -> Self {
        if let Some(path) = &path {
            world.recent.add(path);
        }
        Self {
            world: world.clone(),
            read_only: path.as_ref().is_some_and(|path| world.files.can_change(path).is_err()),
            path,
            saved: text.clone(),
            text,
            problem: None,
            naming: None,
            closing: false,
            browser: None,
            focus: true,
            cursor: (1, 1),
        }
    }

    /// Asks for a name first if there is none.
    fn save(&mut self) -> Option<Action> {
        match self.path.clone() {
            Some(path) if !self.read_only => self.write(path),
            _ => {
                self.ask_for_name();
                None
            }
        }
    }

    fn ask_for_name(&mut self) {
        let name = self.path.as_ref().and_then(|path| path.file_name());
        self.naming = Some(name.map_or(String::new(), |name| name.to_string_lossy().into_owned()));
        self.focus = true;
    }

    /// Never replaces another file.
    fn save_as(&mut self, name: &str) -> Option<Action> {
        let name = name.trim();
        let path = self.folder().join(name);
        self.problem = if name.is_empty() {
            Some("Type a name first".into())
        } else if self.world.files.file(&path).is_ok() {
            Some(format!("{name} already exists"))
        } else {
            return self.write(path);
        };
        None
    }

    /// Where a new file ends up: next to the one that is open, if that is possible.
    fn folder(&self) -> &Path {
        let folder = self.path.as_deref().filter(|_| !self.read_only).and_then(Path::parent);
        folder.unwrap_or(FOLDER.as_ref())
    }

    /// Closes the window afterwards, if somebody wanted that.
    fn write(&mut self, path: PathBuf) -> Option<Action> {
        if let Err(error) = self.world.files.write(&path, self.text.as_bytes()) {
            self.problem = Some(format!("Cannot save: {}", reason(&error)));
            return None;
        }
        self.world.recent.add(&path);
        self.saved.clone_from(&self.text);
        (self.path, self.read_only) = (Some(path), false);
        (self.problem, self.naming, self.focus) = (None, None, true);
        std::mem::take(&mut self.closing).then_some(Action::Close)
    }

    fn show_text(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let mut unchangeable = self.text.as_str();
            let text = match self.read_only {
                true => egui::TextEdit::multiline(&mut unchangeable),
                false => egui::TextEdit::multiline(&mut self.text),
            };
            // Also a click below the last line is meant for the text.
            let text = text.desired_width(f32::INFINITY).min_size(ui.available_size());
            let text = ui::text(ui, text.lock_focus(true));
            if self.naming.is_none() && std::mem::take(&mut self.focus) {
                text.response.request_focus();
            }
            if let Some(range) = text.cursor_range {
                self.cursor = position(&self.text, range.primary.index.0);
            }
        });
    }
}

/// Line and column after this many letters, from 1.
fn position(text: &str, letters: usize) -> (usize, usize) {
    text.chars().take(letters).fold((1, 1), |(line, column), char| match char {
        '\n' => (line + 1, 1),
        _ => (line, column + 1),
    })
}

impl App for Editor {
    fn title(&self) -> String {
        self.path.as_ref().map_or("New file".into(), |path| path.display().to_string())
    }

    fn short_title(&self) -> String {
        let name = self.path.as_ref().and_then(|path| path.file_name());
        name.map_or("New file".into(), |name| name.to_string_lossy().into_owned())
    }

    fn show(&mut self, ui: &mut egui::Ui, now: &Now) -> Option<Action> {
        self.focus |= now.activated;
        ui::paper(ui);
        let mut action = self.show_toolbar(ui);
        if self.naming.is_some() {
            action = self.show_name(ui).or(action);
        } else if self.closing && self.is_unsaved() {
            action = self.show_question(ui).or(action);
        }
        // The rest, without the line at the bottom.
        let bottom = ui::bar_height(ui) + ui.spacing().item_spacing.y;
        let height = ui.available_height() - bottom;
        let mut browser = self.browser.take();
        ui::page(ui, height, |ui| match &mut browser {
            Some(browser) => action = browser.show(ui, now).or(action.take()),
            None => self.show_text(ui),
        });
        if matches!(action, Some(Action::Edit(..))) {
            self.focus = true;
        } else if self.browser.is_none() {
            self.browser = browser;
        }
        self.show_state(ui);
        action
    }

    fn file(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn load(&mut self, path: &Path, text: &str) -> bool {
        if self.is_unsaved() {
            return false;
        }
        *self = Self::new(&self.world, Some(path.into()), text.into());
        true
    }

    fn is_unsaved(&self) -> bool {
        self.text != self.saved
    }

    fn ask(&mut self) {
        self.closing = true;
        // The question is not there at the same time.
        (self.browser, self.naming) = (None, None);
    }
}

#[cfg(test)]
mod tests;
