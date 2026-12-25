//! What is above and below the text of the editor.

use std::path::Path;

use egui::{Align, Button, Key, Layout, TextEdit, Ui};

use super::{Action, App, Browser, Editor};
use crate::files::{read_text, reason};
use crate::{icons, ui};

impl Editor {
    /// Opening on the left, everything else on the right.
    pub(super) fn show_toolbar(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        ui::bar(ui, |ui| {
            let open = format!("{} Open {}", icons::OPEN, icons::DOWN);
            ui::paper_menu(open).ui(ui, |ui| action = self.show_recent(ui));
            if self.browser.is_some() && ui.button("Cancel").clicked() {
                (self.browser, self.focus) = (None, true);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui::paper_menu(icons::MENU)
                    .ui(ui, |ui| action = self.show_menu(ui).or(action.take()));
                let save = Button::new(format!("{} Save", icons::SAVE));
                if ui.add_enabled(self.can_save(), save).clicked() {
                    action = self.save().or(action.take());
                }
            });
        });
        action
    }

    fn can_save(&self) -> bool {
        self.browser.is_none() && !self.read_only && (self.is_unsaved() || self.path.is_none())
    }

    /// The last files, and a way to all others.
    fn show_recent(&mut self, ui: &mut Ui) -> Option<Action> {
        ui.set_min_width(260.0);
        let mut paths = self.world.recent.paths();
        // The others were removed, or never saved.
        paths
            .retain(|path| self.path.as_ref() != Some(path) && self.world.files.file(path).is_ok());
        let mut action = None;
        for path in &paths {
            let [name, folder] = [path.file_name(), path.parent().map(Path::as_os_str)]
                .map(|part| part.unwrap_or_default().to_string_lossy().into_owned());
            if ui.add(Button::new(name).shortcut_text(folder)).clicked() {
                action = self.open(path);
            }
        }
        if !paths.is_empty() {
            ui.separator();
        }
        if ui.button("Other file..").clicked() {
            self.pick();
        }
        action
    }

    fn show_menu(&mut self, ui: &mut Ui) -> Option<Action> {
        ui.set_min_width(160.0);
        let mut action = None;
        if ui.button(format!("{} New", icons::NEW_FILE)).clicked() {
            action = Some(Action::NewFile);
        }
        if ui.button(format!("{} Open..", icons::OPEN)).clicked() {
            self.pick();
        }
        ui.separator();
        let save = Button::new(format!("{} Save", icons::SAVE));
        if ui.add_enabled(self.can_save(), save).clicked() {
            action = self.save();
        }
        let save_as = Button::new(format!("{} Save as..", icons::COPY));
        if ui.add_enabled(self.browser.is_none(), save_as).clicked() {
            self.ask_for_name();
        }
        ui.separator();
        if ui.button(format!("{} Close", icons::CLOSE)).clicked() {
            match self.is_unsaved() {
                true => self.ask(),
                false => action = Some(Action::Close),
            }
        }
        action
    }

    /// Shows the list of files instead of the text.
    fn pick(&mut self) {
        let folder = self.path.as_deref().and_then(Path::parent);
        let folder = folder.unwrap_or(super::FOLDER.as_ref());
        self.browser = Some(Browser::at(self.world.files.clone(), folder));
        self.naming = None;
    }

    fn open(&mut self, path: &Path) -> Option<Action> {
        match read_text(&*self.world.files, path) {
            Ok(text) => {
                self.browser = None;
                Some(Action::Edit(path.into(), text))
            }
            Err(error) => {
                self.problem = Some(format!("{}: {}", path.display(), reason(&error)));
                None
            }
        }
    }

    /// Asks for the name of the file.
    pub(super) fn show_name(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut name = self.naming.take()?;
        let (mut save, mut cancel) = (false, false);
        ui::bar(ui, |ui| {
            ui.label("Name");
            let field = ui.add(TextEdit::singleline(&mut name).desired_width(200.0));
            if std::mem::take(&mut self.focus) {
                field.request_focus();
            }
            save = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            ui.weak(format!("in {}", self.folder().display()));
            save |= ui.button("Save").clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if cancel {
            (self.closing, self.problem, self.focus) = (false, None, true);
            return None;
        }
        self.naming = Some(name.clone());
        if !save {
            return None;
        }
        // After a problem the name can be corrected at once.
        self.focus = true;
        self.save_as(&name)
    }

    /// Asks what to do with a text that is not saved.
    pub(super) fn show_question(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        ui::bar(ui, |ui| {
            ui.colored_label(ui.visuals().warn_fg_color, "Save before closing?");
            if ui.button("Save").clicked() {
                action = self.save();
            }
            if ui.button("Close without saving").clicked() {
                action = Some(Action::Close);
            }
            if ui.button("Cancel").clicked() {
                (self.closing, self.focus) = (false, true);
            }
        });
        action
    }

    /// Whether it is saved, and where the cursor is.
    pub(super) fn show_state(&self, ui: &mut Ui) {
        ui::bar(ui, |ui| {
            if let Some(problem) = &self.problem {
                ui.colored_label(ui.visuals().warn_fg_color, problem);
            } else if self.read_only {
                ui.weak("Cannot be changed");
            } else if self.is_unsaved() {
                ui.label("Not saved");
            } else if self.path.is_some() {
                ui.weak("Saved");
            }
            if self.browser.is_none() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    // The corner to resize the window is there.
                    ui.add_space(12.0);
                    ui.weak(format!("Line {}, column {}", self.cursor.0, self.cursor.1));
                });
            }
        });
    }
}
