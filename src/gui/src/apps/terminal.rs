//! A command line: runs what is typed and shows the output.

use std::time::Duration;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Sense, vec2};

use super::{Action, App, Now, World};
use crate::canvas::Color;
use crate::commands::Session;
use crate::event::Key;
use crate::text::{Line, PLAIN, plain};

const CURSOR: Color = 0x3d8bfd;
/// While another window gets the keys.
const CURSOR_INACTIVE: Color = 0x4a5263;
const FOLDER: Color = 0x5c9dff;
const FONT_SIZE: f32 = 15.0;
const MAX_LINES: usize = 1000;
/// How often to look for output of commands in the background.
const PROGRESS: Duration = Duration::from_millis(50);
/// Room for the scroll bar.
const MARGIN: f32 = 12.0;

type Row = Vec<(char, Color)>;

pub struct Terminal {
    session: Session,
    /// Entered commands and their output.
    lines: Vec<Line>,
    /// The line being typed, without the prompt.
    input: String,
    /// Has to go to the end, because something was typed.
    to_end: bool,
    /// Earlier inputs, the oldest first.
    history: Vec<String>,
    /// Which of them is shown; behind the last one is what is being typed.
    recalled: usize,
}

impl Terminal {
    pub fn new(world: &World) -> Self {
        Self {
            session: Session::new(world.files.clone(), world.machine.clone()),
            lines: Vec::new(),
            input: String::new(),
            to_end: false,
            history: Vec::new(),
            recalled: 0,
        }
    }

    fn enter(&mut self) -> Option<Action> {
        self.lines.push(self.typing());
        let input = std::mem::take(&mut self.input);
        let output = self.session.run(&input);
        if !input.trim().is_empty() && self.history.last() != Some(&input) {
            self.history.push(input);
        }
        self.recalled = self.history.len();
        if output.clear {
            self.lines.clear();
        }
        self.print(output.lines);
        output.action
    }

    fn print(&mut self, lines: Vec<Line>) {
        self.lines.extend(lines);
        let excess = self.lines.len().saturating_sub(MAX_LINES);
        self.lines.drain(..excess);
    }

    fn complete(&mut self) {
        let (input, choices) = self.session.complete(&self.input);
        self.input = input;
        if !choices.is_empty() {
            self.print(vec![self.typing(), plain(choices.join("  "))]);
        }
    }

    /// Show another one of the earlier inputs.
    fn recall(&mut self, index: usize) {
        self.recalled = index.min(self.history.len());
        self.input = self.history.get(self.recalled).cloned().unwrap_or_default();
    }

    /// The prompt and what was typed so far.
    fn typing(&self) -> Line {
        let folder = self.session.folder.display().to_string();
        vec![(folder, FOLDER), (format!("> {}", self.input), PLAIN)]
    }

    /// Everything wrapped to the given width, with a space where the cursor goes.
    fn rows(&self, columns: usize) -> Vec<Row> {
        let mut typing = self.typing();
        typing.push((" ".into(), PLAIN));
        let mut rows = Vec::new();
        for line in self.lines.iter().chain([&typing]) {
            let chars: Row = line
                .iter()
                .flat_map(|(text, color)| text.chars().map(move |char| (char, *color)))
                .collect();
            if chars.is_empty() {
                rows.push(chars);
            } else {
                rows.extend(chars.chunks(columns).map(<[_]>::to_vec));
            }
        }
        rows
    }
}

impl App for Terminal {
    fn title(&self) -> String {
        "Terminal".into()
    }

    fn size(&self) -> [f32; 2] {
        [900.0, 560.0]
    }

    fn key(&mut self, key: Key, now: &Now) -> Option<Action> {
        self.to_end = true;
        match key {
            Key::Char(char) => self.input.push(char),
            Key::Backspace => {
                self.input.pop();
            }
            Key::Up => self.recall(self.recalled.saturating_sub(1)),
            Key::Down => self.recall(self.recalled + 1),
            Key::Tab => self.complete(),
            Key::Enter => {
                self.session.settings = now.settings.clone();
                return self.enter();
            }
            _ => {}
        }
        None
    }

    fn show(&mut self, ui: &mut egui::Ui, now: &Now) -> Option<Action> {
        if self.session.is_running() {
            let lines = self.session.progress();
            self.print(lines);
            ui.ctx().request_repaint_after(PROGRESS);
        }
        // Measured with many letters, because their positions may be rounded.
        let sample = "0".repeat(100);
        let sample = ui.painter().layout_no_wrap(sample, font(), Color32::WHITE).size();
        let (letter, height) = (sample.x / 100.0, sample.y);
        let columns = ((ui.available_width() - MARGIN) / letter).max(1.0) as usize;
        let rows = self.rows(columns);

        ui.spacing_mut().item_spacing.y = 0.0;
        let mut area = egui::ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true);
        if std::mem::take(&mut self.to_end) {
            let hidden = rows.len() as f32 * height - ui.available_height();
            area = area.vertical_scroll_offset(hidden.max(0.0));
        }
        let cursor = if now.active { CURSOR } else { CURSOR_INACTIVE };
        area.show_rows(ui, height, rows.len(), |ui, visible| {
            for n in visible {
                let size = vec2(ui.available_width(), height);
                let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                let text = layout(&rows[n], (n == rows.len() - 1).then_some(cursor));
                let text = ui.painter().layout_job(text);
                ui.painter().galley(rect.min, text, Color32::WHITE);
            }
        });
        None
    }
}

fn font() -> FontId {
    FontId::monospace(FONT_SIZE)
}

/// One row in its colors. The cursor is behind its last letter.
fn layout(row: &Row, cursor: Option<Color>) -> LayoutJob {
    let mut job = LayoutJob::default();
    let end = if cursor.is_some() { row.len() - 1 } else { row.len() };
    for part in row[..end].chunk_by(|a, b| a.1 == b.1) {
        let text: String = part.iter().map(|(char, _)| char).collect();
        job.append(&text, 0.0, TextFormat::simple(font(), convert(part[0].1)));
    }
    if let Some(cursor) = cursor {
        let format = TextFormat { background: convert(cursor), ..TextFormat::default() };
        job.append(" ", 0.0, TextFormat { font_id: font(), expand_bg: 0.0, ..format });
    }
    job
}

fn convert(color: Color) -> Color32 {
    let [_, red, green, blue] = color.to_be_bytes();
    Color32::from_rgb(red, green, blue)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::tests::world;
    use crate::settings::Settings;

    fn press(terminal: &mut Terminal, key: Key) -> Option<Action> {
        let settings = Settings::default();
        terminal.key(key, &Now { settings: &settings, active: true, activated: false })
    }

    fn typed(keys: &str) -> Terminal {
        let mut terminal = Terminal::new(&world());
        for char in keys.chars() {
            let key = match char {
                '\n' => Key::Enter,
                '<' => Key::Backspace,
                '\t' => Key::Tab,
                _ => Key::Char(char),
            };
            press(&mut terminal, key);
        }
        terminal
    }

    fn rows(terminal: &Terminal, columns: usize) -> Vec<String> {
        let text = |row: Row| row.iter().map(|(char, _)| char).collect();
        terminal.rows(columns).into_iter().map(text).collect()
    }

    #[test]
    fn enter_runs_the_command_and_starts_a_new_line() {
        let terminal = typed("nopp<e\n\ncd /\nyou");
        let expected = [
            "/data> nope",
            "unknown command: nope (try help)",
            "/data> ",
            "/data> cd /",
            "/> you ",
        ];
        assert_eq!(rows(&terminal, 80), expected);
    }

    #[test]
    fn tab_completes_or_shows_the_choices() {
        assert_eq!(rows(&typed("cat s\t"), 80), ["/data> cat settings  "]);
        let choices = ["/data> c", "cat  cd  clear  config  cp", "/data> c "];
        assert_eq!(rows(&typed("c\t"), 80), choices);
    }

    #[test]
    fn clear_leaves_only_the_prompt() {
        assert_eq!(rows(&typed("help\ncd /\nclear\n"), 80), ["/>  "]);
    }

    #[test]
    fn arrow_keys_bring_back_earlier_inputs() {
        let mut terminal = typed("cd /\nhelp\nhelp\n\n");
        let mut after = |key| {
            press(&mut terminal, key);
            terminal.input.clone()
        };
        assert_eq!(after(Key::Up), "help");
        assert_eq!(after(Key::Up), "cd /");
        assert_eq!(after(Key::Up), "cd /");
        assert_eq!(after(Key::Down), "help");
        assert_eq!(after(Key::Down), "");
        assert_eq!(after(Key::Down), "");
        assert_eq!(after(Key::Up), "help");
    }

    #[test]
    fn exit_asks_to_power_off() {
        assert_eq!(press(&mut typed("exit"), Key::Enter), Some(Action::PowerOff));
    }

    #[test]
    fn backspace_stops_at_the_prompt() {
        assert_eq!(rows(&typed("b<<<"), 80), ["/data>  "]);
    }

    #[test]
    fn long_lines_wrap_and_leave_room_for_the_cursor() {
        assert_eq!(rows(&typed("abcd"), 9), ["/data> ab", "cd "]);
        assert_eq!(rows(&typed("ab"), 9), ["/data> ab", " "]);
    }
}
