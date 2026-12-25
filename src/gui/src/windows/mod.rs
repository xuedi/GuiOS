//! The open windows: which one is active, which are minimized, and what they do with each
//! other.

use std::path::Path;

use crate::activity::Topic;
use crate::apps::{self, Action, App, Editor, Kind, Now, World};
use crate::event::Key;
use crate::icons::Icon;
use crate::settings::Settings;
use crate::ui::{self, TitleButton};

struct Window {
    /// Never changes and is never used again, unlike its place in the top bar.
    number: usize,
    /// Of its `Kind`.
    name: &'static str,
    icon: Icon,
    app: Box<dyn App>,
    minimized: bool,
    /// Fills everything between the two bars.
    maximized: bool,
    /// The one with the highest number was active last.
    used: usize,
}

impl Window {
    /// How egui remembers it. A maximized one is something else, so that it still knows
    /// where the window was before.
    fn id(&self) -> String {
        let state = if self.maximized { " maximized" } else { "" };
        format!("window {}{state}", self.number)
    }

    /// The content, which returns what the app wants. It stays the same for egui when the
    /// window is maximized, for example how far it is scrolled.
    fn show(&mut self, ui: &mut egui::Ui, now: &Now) -> Option<Action> {
        let id = ui::window_id(&format!("content {}", self.number));
        ui.scope_builder(egui::UiBuilder::new().scope_id(id), |ui| self.app.show(ui, now)).inner
    }
}

/// What the top bar shows of a window. It looks the same whether the window is minimized,
/// maximized or neither.
#[derive(Debug, PartialEq)]
pub struct Entry {
    pub icon: Icon,
    pub title: String,
    pub active: bool,
}

pub struct Windows {
    world: World,
    /// In the order of the top bar, the oldest first.
    open: Vec<Window>,
    /// How many there have been.
    count: usize,
    /// Counts up whenever a window becomes active.
    clock: usize,
    /// Number of the window that was active when they were last shown.
    shown: Option<usize>,
    /// The scale and where each window was when the mouse button was last used.
    places: (Option<f32>, Vec<(usize, egui::Rect)>),
}

impl Windows {
    pub fn new(world: World) -> Self {
        Self {
            world,
            open: Vec::new(),
            count: 0,
            clock: 0,
            shown: None,
            places: Default::default(),
        }
    }

    pub fn open(&mut self, kind: &Kind) {
        let existing = self.open.iter().position(|window| window.name == kind.name);
        match existing {
            Some(index) if kind.single => self.activate(index),
            _ => self.add(kind, (kind.new)(&self.world)),
        }
    }

    fn add(&mut self, kind: &Kind, app: Box<dyn App>) {
        let long = format!("Windows: opened {}", kind.name);
        let short = format!("{} opened", kind.name);
        self.world.activities.add_visible(Topic::Ux, kind.icon, short, long);
        self.count += 1;
        let (number, minimized, maximized) = (self.count, false, false);
        self.open.push(Window {
            number,
            name: kind.name,
            icon: kind.icon,
            app,
            minimized,
            maximized,
            used: 0,
        });
        self.activate(self.open.len() - 1);
    }

    /// The window that gets the keys: the last one that was used and is still visible.
    fn active(&self) -> Option<usize> {
        let visible = self.open.iter().enumerate().filter(|(_, window)| !window.minimized);
        visible.max_by_key(|(_, window)| window.used).map(|(index, _)| index)
    }

    /// Brings a window to the front, also if it was minimized. Ignores numbers that are too
    /// high.
    pub fn activate(&mut self, index: usize) {
        if let Some(window) = self.open.get_mut(index) {
            self.clock += 1;
            window.used = self.clock;
            window.minimized = false;
        }
    }

    /// A click on an entry in the top bar. If the window is already active, it goes from
    /// maximized to normal and from normal to minimized.
    pub fn toggle(&mut self, index: usize) {
        if self.active() != Some(index) {
            self.activate(index);
        } else if self.open[index].maximized {
            self.maximize(index, false);
        } else {
            self.open[index].minimized = true;
            self.note(index, "minimized", "");
        }
    }

    fn maximize(&mut self, index: usize, maximized: bool) {
        self.open[index].maximized = maximized;
        self.note(index, if maximized { "maximized" } else { "restored" }, "");
        self.activate(index);
        // It has to come to the front again, because it is something else for egui now.
        self.shown = None;
    }

    /// Something that the user did with a window.
    fn note(&self, index: usize, what: &str, details: &str) {
        let window = &self.open[index];
        let long = format!("Windows: {what} {}{details}", window.app.title());
        let short = format!("{} {what}", window.name);
        self.world.activities.add_visible(Topic::Ux, window.icon, short, long);
    }

    /// Notes when a window was moved or resized: compares where it is when the mouse button
    /// is pressed and released.
    fn watch(&mut self, context: &egui::Context, scale: Option<f32>) {
        let (pressed, released) =
            context.input(|input| (input.pointer.any_pressed(), input.pointer.any_released()));
        if !pressed && !released {
            return;
        }
        let places: Vec<(usize, egui::Rect)> = (self.open.iter())
            .filter(|window| !window.maximized && !window.minimized)
            .filter_map(|window| {
                let id = ui::window_id(&window.id());
                Some((window.number, context.memory(|memory| memory.area_rect(id))?))
            })
            .collect();
        // Another scale also moves them, but nobody did that by hand.
        if released && self.places.0 == scale {
            for (number, now) in &places {
                let before = self.places.1.iter().find(|(other, _)| other == number);
                let Some((_, before)) = before else { continue };
                let far = |change: egui::Vec2| change.length() > 1.0;
                let index = self.index(*number).expect("it is open");
                if far(now.size() - before.size()) {
                    let details = format!(" to {:.0} x {:.0}", now.width(), now.height());
                    self.note(index, "resized", &details);
                } else if far(now.min - before.min) {
                    self.note(index, "moved", &format!(" to {:.0}, {:.0}", now.min.x, now.min.y));
                }
            }
        }
        self.places = (scale, places);
    }

    /// Goes to the next or the previous window, around the ends. Skips minimized ones,
    /// unless there are no others.
    pub fn step(&mut self, forward: bool) {
        let Some(active) = self.active() else {
            return self.activate(if forward { 0 } else { self.open.len().saturating_sub(1) });
        };
        let count = self.open.len();
        let next = (1..count)
            .map(|n| if forward { active + n } else { active + count - n } % count)
            .find(|index| !self.open[*index].minimized);
        if let Some(next) = next {
            self.activate(next);
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        let active = self.active();
        let entry = |(index, window): (usize, &Window)| Entry {
            icon: window.icon,
            title: window.app.short_title(),
            active: active == Some(index),
        };
        self.open.iter().enumerate().map(entry).collect()
    }

    /// Lets all apps look for what happened in the background. Returns whether something
    /// has to be drawn again.
    pub fn update(&mut self) -> bool {
        let mut changed = false;
        for window in &mut self.open {
            changed |= window.app.update(!window.minimized);
        }
        changed
    }

    #[cfg(test)]
    pub fn is_minimized(&self, index: usize) -> bool {
        self.open[index].minimized
    }

    /// Passes a key to the active window. Returns what is left to do.
    pub fn key(&mut self, key: Key, settings: &Settings) -> Option<Action> {
        let active = self.active()?;
        let window = &mut self.open[active];
        let number = window.number;
        let action = window.app.key(key, &Now { settings, active: true, activated: false })?;
        self.carry_out(number, action)
    }

    /// Returns what is left to do.
    pub fn show(
        &mut self,
        context: &egui::Context,
        area: egui::Rect,
        settings: &Settings,
    ) -> Option<Action> {
        let active = self.active().map(|index| self.open[index].number);
        let changed = self.shown != active;
        self.shown = active;
        if changed {
            // The keys must not go to a text field in another window.
            context.memory_mut(|memory| memory.stop_text_input());
        }

        let mut actions = Vec::new();
        let mut closing = Vec::new();
        let mut maximizing = None;
        let mut minimizing = None;
        for window in self.open.iter_mut().filter(|window| !window.minimized) {
            let id = window.id();
            let is_active = active == Some(window.number);
            if changed && is_active {
                ui::raise(context, &id);
            }
            let now = Now { settings, active: is_active, activated: changed && is_active };
            if window.maximized {
                ui::maximized(context, &id, area, |ui| {
                    let action = window.show(ui, &now);
                    actions.extend(action.map(|action| (window.number, action)));
                });
                continue;
            }
            let buttons: &[TitleButton] = match window.app.resizable() {
                true => &[TitleButton::Minimize, TitleButton::Maximize],
                false => &[TitleButton::Minimize],
            };
            // Not exactly on top of the one before.
            let offset = ((window.number - 1) % 8) as f32 * 32.0;
            let mut open = true;
            ui::window(context, &id, &window.app.title())
                .open(&mut open)
                .default_pos(area.min + egui::vec2(60.0 + offset, 40.0 + offset))
                .default_size(window.app.size())
                .resizable(window.app.resizable())
                .constrain_to(area)
                .show(context, |ui| {
                    match ui::title_buttons(ui, buttons) {
                        Some(TitleButton::Minimize) => {
                            window.minimized = true;
                            minimizing = Some(window.number);
                        }
                        Some(TitleButton::Maximize) => maximizing = Some(window.number),
                        None => {}
                    }
                    let action = window.show(ui, &now);
                    actions.extend(action.map(|action| (window.number, action)));
                });
            if !open {
                closing.push(window.number);
            }
        }

        // egui has already brought the window to the front and knows what was clicked in it.
        if let Some(id) = ui::pressed_window(context)
            && let Some(index) = self.open.iter().position(|w| ui::window_id(&w.id()) == id)
            && !self.open[index].minimized
        {
            self.activate(index);
            self.shown = Some(self.open[index].number);
        }
        self.watch(context, settings.scale);
        if let Some(index) = minimizing.and_then(|number| self.index(number)) {
            self.note(index, "minimized", "");
        }
        if let Some(index) = maximizing.and_then(|number| self.index(number)) {
            self.maximize(index, true);
            context.request_repaint();
        }
        for number in closing {
            self.close(number);
        }
        let mut left = None;
        for (number, action) in actions {
            left = self.carry_out(number, action).or(left);
        }
        left
    }

    /// Turns GuiOS off, unless something is not saved. Returns what is left to do.
    pub fn power_off(&mut self) -> Option<Action> {
        let first = self.open.iter().position(|window| window.app.is_unsaved());
        let Some(first) = first else { return Some(Action::PowerOff) };
        for window in self.open.iter_mut().filter(|window| window.app.is_unsaved()) {
            window.app.ask();
        }
        self.activate(first);
        None
    }

    fn index(&self, number: usize) -> Option<usize> {
        self.open.iter().position(|window| window.number == number)
    }

    /// Closes a window, or lets it ask what to do if something is not saved.
    fn close(&mut self, number: usize) {
        let Some(index) = self.index(number) else { return };
        if self.open[index].app.is_unsaved() {
            self.open[index].app.ask();
            self.activate(index);
        } else {
            self.remove(index);
        }
    }

    fn remove(&mut self, index: usize) {
        let window = self.open.remove(index);
        let long = format!("Windows: closed {}", window.app.title());
        let short = format!("{} closed", window.name);
        self.world.activities.add_visible(Topic::Ux, window.icon, short, long);
    }

    /// Does what the window with this number wants, or returns it if that is not possible
    /// here.
    fn carry_out(&mut self, number: usize, action: Action) -> Option<Action> {
        match action {
            Action::OpenConfig => self.open(&apps::CONFIG),
            Action::NewFile => self.open(&apps::EDITOR),
            Action::Edit(path, text) => self.edit(number, &path, text),
            Action::Close => {
                if let Some(index) = self.index(number) {
                    self.remove(index);
                }
            }
            Action::PowerOff => return self.power_off(),
            Action::Screenshot | Action::Set(_) => return Some(action),
        }
        None
    }

    /// Shows a file where it is already open, or in the window that asked for it, or in a
    /// new one.
    fn edit(&mut self, number: usize, path: &Path, text: String) {
        if let Some(index) = self.open.iter().position(|w| w.app.file() == Some(path)) {
            return self.activate(index);
        }
        if let Some(index) = self.index(number)
            && self.open[index].app.load(path, &text)
        {
            return;
        }
        let editor = Editor::new(&self.world, Some(path.into()), text);
        self.add(&apps::EDITOR, Box::new(editor));
    }
}

#[cfg(test)]
mod tests;
