//! Goes through the folders and opens files. Always a list, folders on top.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use egui::{Align2, Color32, Rect, Sense, Stroke, TextStyle, Ui, pos2, vec2};

use super::{Action, App, Now};
use crate::files::{Entry, Files, Kind, is_folder, read_text, reason};
use crate::icons::{self, Icon};
use crate::listing;

const ROW: f32 = 26.0;
/// Ends of the names of files that the editor can show.
const TEXT: [&str; 12] =
    ["txt", "md", "conf", "toml", "json", "log", "rs", "sh", "html", "css", "js", "csv"];
/// Distance of the columns from the right side.
const TIME: f32 = 8.0;
const SIZE: f32 = 176.0;
const NAME: f32 = 256.0;
/// Seconds until the folder is read again, because something else may have changed it.
const REFRESH: f64 = 1.0;
/// Seconds between the two clicks that open something.
const DOUBLE_CLICK: f64 = 0.5;

pub struct Browser {
    files: Rc<dyn Files>,
    folder: PathBuf,
    /// Earlier folders, for the button "Back".
    back: Vec<PathBuf>,
    /// What is in the folder and whether it is a folder itself.
    entries: Vec<(Entry, bool)>,
    /// Why the folder cannot be shown.
    problem: Option<String>,
    /// Why the picked file cannot be opened.
    message: Option<String>,
    selected: Option<String>,
    /// When it was clicked, by the clock of egui.
    clicked: f64,
    /// When the folder was read, by the same clock.
    read: Option<f64>,
}

impl Browser {
    pub fn new(files: Rc<dyn Files>) -> Self {
        Self::at(files, Path::new("/data"))
    }

    pub fn at(files: Rc<dyn Files>, folder: &Path) -> Self {
        Self {
            files,
            folder: folder.into(),
            back: Vec::new(),
            entries: Vec::new(),
            problem: None,
            message: None,
            selected: None,
            clicked: 0.0,
            read: None,
        }
    }

    fn go(&mut self, folder: PathBuf) {
        self.folder = folder;
        self.message = None;
        self.selected = None;
        self.read = None;
    }

    fn refresh(&mut self, ui: &Ui) {
        let now = ui.input(|input| input.time);
        if self.read.is_none_or(|read| now >= read + REFRESH) {
            self.read = Some(now);
            let entries = self.files.folder(&self.folder);
            self.problem = entries.as_ref().err().map(reason);
            self.entries = sorted(&*self.files, &self.folder, entries.unwrap_or_default());
        }
        ui.ctx().request_repaint_after_secs(REFRESH as f32);
    }

    /// The button "Back" and one for each folder of the path.
    fn show_path(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(!self.back.is_empty(), egui::Button::new(icons::BACK.to_string()))
                .on_hover_text("Back")
                .clicked()
                && let Some(folder) = self.back.pop()
            {
                self.go(folder);
                ui.request_repaint();
            }
            ui.spacing_mut().item_spacing.x = 2.0;
            let folders: Vec<PathBuf> = self.folder.ancestors().map(Path::to_path_buf).collect();
            for folder in folders.into_iter().rev() {
                let name = folder.file_name().map_or("/".into(), |name| name.to_string_lossy());
                let current = folder == self.folder;
                if ui.selectable_label(current, name).clicked() && !current {
                    self.back.push(self.folder.clone());
                    self.go(folder);
                    ui.request_repaint();
                }
            }
        });
    }

    /// Returns the name of what was double-clicked and whether it is a folder.
    fn show_entries(&mut self, ui: &mut Ui) -> Option<(String, bool)> {
        let grey = ui.visuals().weak_text_color();
        let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
        row(ui, header, ["Name", "Size", "Modified"], [grey; 2]);
        ui.painter().hline(header.x_range(), header.bottom(), Stroke::new(1.0, grey));

        ui.spacing_mut().item_spacing.y = 0.0;
        let mut picked = None;
        let now = ui.input(|input| input.time);
        let list = egui::ScrollArea::vertical().auto_shrink(false).id_salt(&self.folder);
        list.show_rows(ui, ROW, self.entries.len(), |ui, visible| {
            for (entry, is_folder) in &self.entries[visible] {
                let size = vec2(ui.available_width(), ROW);
                let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                let selected = self.selected.as_ref() == Some(&entry.name);
                if selected {
                    ui.painter().rect_filled(rect, 4.0, ui.visuals().selection.bg_fill);
                } else if response.hovered() {
                    ui.painter().rect_filled(rect, 4.0, ui.visuals().faint_bg_color);
                }
                let strong = ui.visuals().strong_text_color();
                let marked = ui.visuals().selection.stroke.color;
                let name = if selected { marked } else { strong };
                let side = if selected { marked } else { grey };
                let icon = if *is_folder { ui.visuals().hyperlink_color } else { grey };
                let at = pos2(rect.left() + 17.0, rect.center().y);
                let color = if selected { marked } else { icon };
                let font = TextStyle::Body.resolve(ui.style());
                ui.painter().text(
                    at,
                    Align2::CENTER_CENTER,
                    self::icon(entry, *is_folder),
                    font,
                    color,
                );
                let bytes = if *is_folder { "-".into() } else { listing::size(entry) };
                let time = listing::time(entry.modified);
                row(ui, rect, [&entry.name, &bytes, &time], [name, side]);

                // egui also counts clicks on other things, so it would miss some.
                if response.clicked() {
                    let again = selected && now < self.clicked + DOUBLE_CLICK;
                    if again || response.double_clicked() {
                        picked = Some((entry.name.clone(), *is_folder));
                    }
                    self.selected = Some(entry.name.clone());
                    self.clicked = now;
                }
            }
        });
        picked
    }
}

impl App for Browser {
    fn title(&self) -> String {
        "Files".into()
    }

    /// A file that is picked is meant for an editor.
    fn show(&mut self, ui: &mut Ui, _: &Now) -> Option<Action> {
        self.refresh(ui);
        self.show_path(ui);
        if let Some(problem) = self.problem.as_ref().or(self.message.as_ref()) {
            ui.label(problem);
        }
        let (name, is_folder) = self.show_entries(ui)?;
        let path = self.folder.join(&name);
        if is_folder {
            self.back.push(self.folder.clone());
            self.go(path);
            // Show it now, not after the next input.
            ui.request_repaint();
            return None;
        }
        match read_text(&*self.files, &path) {
            Ok(text) => Some(Action::Edit(path, text)),
            Err(error) => {
                self.message = Some(format!("{name}: {}", reason(&error)));
                None
            }
        }
    }
}

/// Folders first, both parts sorted by name. Hidden ones are left out.
fn sorted(files: &dyn Files, folder: &Path, mut entries: Vec<Entry>) -> Vec<(Entry, bool)> {
    entries.retain(|entry| !entry.name.starts_with('.'));
    let mut entries: Vec<(Entry, bool)> = entries
        .into_iter()
        .map(|entry| {
            let is_folder = is_folder(files, folder, &entry);
            (entry, is_folder)
        })
        .collect();
    entries.sort_by_cached_key(|(entry, is_folder)| (!is_folder, entry.name.to_lowercase()));
    entries
}

/// Name, size and time. The colors are for the name and for the others.
fn row(ui: &Ui, rect: Rect, [name, size, time]: [&str; 3], [first, others]: [Color32; 2]) {
    let font = TextStyle::Body.resolve(ui.style());
    let y = rect.center().y;
    // A long name ends where the size begins.
    let end = rect.with_max_x(rect.right() - NAME).intersect(ui.clip_rect());
    let name_at = pos2(rect.left() + 34.0, y);
    let painter = ui.painter();
    painter.with_clip_rect(end).text(name_at, Align2::LEFT_CENTER, name, font.clone(), first);
    for (text, distance) in [(size, SIZE), (time, TIME)] {
        let at = pos2(rect.right() - distance, y);
        painter.text(at, Align2::RIGHT_CENTER, text, font.clone(), others);
    }
}

fn icon(entry: &Entry, is_folder: bool) -> Icon {
    if is_folder {
        return icons::FOLDER;
    }
    // Guessed from the name, because reading every file would take too long.
    let extension = entry.name.rsplit_once('.').map(|(_, extension)| extension);
    let is_text = extension.is_none_or(|extension| TEXT.contains(&extension));
    let is_plain = entry.kind == Kind::File && entry.mode & 0o111 == 0;
    if is_text && is_plain { icons::TEXT_FILE } else { icons::FILE }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tests::{Example, entry};

    #[test]
    fn folders_are_on_top() {
        let entries = vec![
            entry("b", Kind::File, 0o644, 1),
            entry("Zoo", Kind::Folder, 0o755, 1),
            entry(".git", Kind::Folder, 0o755, 1),
            entry("A", Kind::File, 0o644, 1),
            entry("photos", Kind::Folder, 0o755, 1),
            // Leads to a folder, so it is shown as one.
            entry("data", Kind::Link, 0o777, 1),
        ];
        let entries = sorted(&Example, Path::new("/"), entries);
        let names: Vec<&str> = entries.iter().map(|(entry, _)| entry.name.as_str()).collect();
        assert_eq!(names, ["data", "photos", "Zoo", "A", "b"]);
    }

    #[test]
    fn icons_tell_what_the_editor_can_show() {
        let is = |name, kind, mode| icon(&entry(name, kind, mode, 1), kind == Kind::Folder);
        assert_eq!(is("music", Kind::Folder, 0o755), icons::FOLDER);
        assert_eq!(is("settings", Kind::File, 0o644), icons::TEXT_FILE);
        assert_eq!(is("notes.txt", Kind::File, 0o644), icons::TEXT_FILE);
        assert_eq!(is("photo.png", Kind::File, 0o644), icons::FILE);
        assert_eq!(is("init", Kind::File, 0o755), icons::FILE);
    }
}
