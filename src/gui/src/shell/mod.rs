//! The frame around the windows: the top bar with the menu and an entry for each window,
//! the sidebar with the resources, the bottom bar with status information, and the mouse
//! cursor.

mod sidebar;
mod wheel;

use std::time::Instant;

use crate::apps::{self, Action, World};
use crate::canvas::{Area, Canvas, Color, Point};
use crate::event::{Event, Key, PointerEvent};
use crate::icons;
use crate::resources::Resources;
use crate::settings::{Change, Settings};
use crate::status::Status;
use crate::text::{self, CHAR_HEIGHT, CHAR_WIDTH, ICON_SIZE};
use crate::ui::Ui;
use crate::windows::Windows;
use wheel::Wheel;

const BACKGROUND: Color = 0x14171f;
const BAR: Color = 0x232936;
const ENTRY_ACTIVE: Color = 0x3d8bfd;
const TEXT: Color = 0x9aa4b8;
const TEXT_ACTIVE: Color = 0xffffff;
const CURSOR: Color = 0xffffff;
const CURSOR_BORDER: Color = 0x000000;

const BAR_HEIGHT: i32 = 28;
/// At the right end of the top bar.
const ARROW_WIDTH: i32 = 36;
/// Screens up to this width start at scale 1, a 4K screen at 1.5.
const UNSCALED_WIDTH: f32 = 2560.0;
/// Left of the entries.
const MENU_WIDTH: i32 = 76;
const PADDING: i32 = 14;
/// Between an icon and its text.
const ICON_GAP: i32 = 8;
const CURSOR_WIDTH: i32 = 12;
const CURSOR_HEIGHT: i32 = 18;

pub struct Shell {
    /// In interface pixels, so it changes with the scale.
    width: i32,
    height: i32,
    /// In screen pixels.
    screen: (i32, i32),
    scale: f32,
    /// Whether the sidebar and the bottom bar are shown.
    resources: bool,
    status: bool,
    pointer: Point,
    ui: Ui,
    windows: Windows,
    /// Below the resources.
    wheel: Wheel,
}

impl Shell {
    /// Takes the size of the screen and picks a scale that suits it. Starts with a terminal.
    pub fn new(width: i32, height: i32, world: World) -> Self {
        let pointer = Point { x: width / 2, y: height / 2 };
        let screen = (width, height);
        let mut shell = Self {
            width,
            height,
            screen,
            scale: 1.0,
            resources: true,
            status: true,
            pointer,
            ui: Ui::new(),
            wheel: Wheel::new(world.activities.clone()),
            windows: Windows::new(world),
        };
        shell.set_scale((width as f32 / UNSCALED_WIDTH).clamp(1.0, 4.0));
        shell.windows.open(&apps::TERMINAL);
        shell
    }

    pub fn set(&mut self, settings: &Settings) {
        (self.resources, self.status) = (settings.resources, settings.status);
        if let Some(scale) = settings.scale {
            self.set_scale(scale);
        }
        self.ui.refresh();
    }

    fn set_scale(&mut self, scale: f32) {
        // Keep the pointer where it is on the screen.
        let convert = |position: i32| (position as f32 * self.scale / scale) as i32;
        self.pointer = Point { x: convert(self.pointer.x), y: convert(self.pointer.y) };
        self.scale = scale;
        // Rounded up, so that no strip at the edge stays empty.
        self.width = (self.screen.0 as f32 / scale).ceil() as i32;
        self.height = (self.screen.1 as f32 / scale).ceil() as i32;
    }

    /// Pointer positions of incoming events are in screen pixels.
    pub fn handle(&mut self, event: Event) -> Option<Action> {
        let taken = self.ui.handle(event, self.scale);
        let event = event.unscaled(self.scale);
        if let Event::Pointer(
            PointerEvent::Moved(p) | PointerEvent::Pressed(p) | PointerEvent::Released(p),
        ) = event
        {
            self.pointer = p;
        }
        match event {
            // Also while typing into a text field.
            Event::Key(Key::Window(index)) => self.windows.activate(index),
            Event::Key(Key::PreviousWindow) => self.windows.step(false),
            Event::Key(Key::NextWindow) => self.windows.step(true),
            Event::Key(Key::Screenshot) => return Some(Action::Screenshot),
            Event::Key(key) if !taken => return self.windows.key(key, &self.settings()),
            Event::Scroll(steps) if !taken => {
                if self.resources && self.sidebar_area().contains(self.pointer) {
                    self.wheel.turn(steps);
                }
            }
            Event::Pointer(PointerEvent::Pressed(p)) if !taken => {
                if self.arrow_area().contains(p) {
                    return Some(Action::Set(Change::Resources(!self.resources)));
                }
                if let Some(index) = self.entries().iter().position(|area| area.contains(p)) {
                    self.windows.toggle(index);
                }
            }
            _ => {}
        }
        None
    }

    /// What is in use, whether it was chosen or not.
    fn settings(&self) -> Settings {
        Settings { scale: Some(self.scale), resources: self.resources, status: self.status }
    }

    /// Returns what was wanted by a click in a window, if anything.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        status: &Status,
        resources: &Resources,
        now: Instant,
    ) -> Option<Action> {
        canvas.set_scale(self.scale);
        canvas.clear(BACKGROUND);
        self.draw_entries(canvas);
        self.draw_arrow(canvas);
        if self.status {
            self.draw_status(canvas, status);
        }
        let action = self.run_ui(now);
        self.ui.draw(canvas, now);
        if self.resources {
            // On top of the shadows of the windows.
            let rest = sidebar::draw(canvas, self.sidebar_area(), resources, now);
            self.wheel.draw(canvas, rest, now);
        }
        self.draw_cursor(canvas);
        action
    }

    /// The menu and all windows.
    fn run_ui(&mut self, now: Instant) -> Option<Action> {
        // The windows are between the two bars, left of the sidebar.
        let bottom = if self.status { self.height - BAR_HEIGHT } else { self.height };
        let area = egui::Rect::from_min_max(
            egui::pos2(0.0, BAR_HEIGHT as f32),
            egui::pos2(self.content_width() as f32, bottom as f32),
        );
        if self.windows.update() {
            self.ui.refresh();
        }
        let settings = self.settings();
        let mut action = None;
        let Self { ui, windows, screen, scale, .. } = self;
        ui.run(now, *screen, *scale, |context| {
            action = show_menu(context, windows).or(action.take());
            action = action.take().or(windows.show(context, area, &settings));
        });
        action
    }

    /// The right side of the screen, from top to bottom.
    fn sidebar_area(&self) -> Area {
        let x = self.width - sidebar::WIDTH;
        Area { x, y: 0, width: sidebar::WIDTH, height: self.height }
    }

    /// What the sidebar leaves for the windows and both bars.
    fn content_width(&self) -> i32 {
        if self.resources { self.sidebar_area().x } else { self.width }
    }

    /// The right end of the top bar, where a click shows or hides the sidebar.
    fn arrow_area(&self) -> Area {
        Area { x: self.content_width() - ARROW_WIDTH, y: 0, width: ARROW_WIDTH, height: BAR_HEIGHT }
    }

    /// Where the entry of each window is, from left to right. They get narrower when there
    /// are too many.
    fn entries(&self) -> Vec<Area> {
        let entries = self.windows.entries();
        let room = self.arrow_area().x - MENU_WIDTH;
        let widest = room / entries.len().max(1) as i32;
        let mut x = MENU_WIDTH;
        let mut areas = Vec::new();
        for (n, entry) in entries.iter().enumerate() {
            let letters = (number(n) + &entry.title).chars().count() as i32;
            let width = (letters * CHAR_WIDTH + ICON_SIZE + ICON_GAP + 2 * PADDING).min(widest);
            areas.push(Area { x, y: 0, width, height: BAR_HEIGHT });
            x += width;
        }
        areas
    }

    fn draw_status(&self, canvas: &mut Canvas, status: &Status) {
        let top = self.height - BAR_HEIGHT;
        let width = self.content_width();
        canvas.fill(Area { x: 0, y: top, width, height: BAR_HEIGHT }, BAR);
        let y = top + (BAR_HEIGHT - CHAR_HEIGHT) / 2;
        text::draw(canvas, Point { x: PADDING, y }, &status.left, TEXT);
        let middle_width = status.middle.chars().count() as i32 * CHAR_WIDTH;
        let x = (width - middle_width) / 2;
        text::draw(canvas, Point { x, y }, &status.middle, TEXT);
        let right_width = status.right.chars().count() as i32 * CHAR_WIDTH;
        let x = width - PADDING - right_width;
        text::draw(canvas, Point { x, y }, &status.right, TEXT);
    }

    fn draw_entries(&self, canvas: &mut Canvas) {
        canvas.fill(Area { x: 0, y: 0, width: self.content_width(), height: BAR_HEIGHT }, BAR);
        for (n, (entry, area)) in self.windows.entries().iter().zip(self.entries()).enumerate() {
            if entry.active {
                canvas.fill(area, ENTRY_ACTIVE);
            }
            let color = if entry.active { TEXT_ACTIVE } else { TEXT };
            let number = number(n);
            let at = |x| Point { x, y: (BAR_HEIGHT - CHAR_HEIGHT) / 2 };
            text::draw(canvas, at(area.x + PADDING), &number, color);
            let icon = area.x + PADDING + number.len() as i32 * CHAR_WIDTH;
            let y = (BAR_HEIGHT - ICON_SIZE) / 2;
            text::draw_icon(canvas, Point { x: icon, y }, entry.icon, color);
            let title = icon + ICON_SIZE + ICON_GAP;
            let letters = (area.x + area.width - PADDING - title).max(0) / CHAR_WIDTH;
            let text: String = entry.title.chars().take(letters as usize).collect();
            text::draw(canvas, at(title), &text, color);
        }
    }

    /// Points to where the sidebar goes with a click: out of the screen or back in.
    fn draw_arrow(&self, canvas: &mut Canvas) {
        let area = self.arrow_area();
        let (x, y) = (area.x + area.width / 2, area.y + area.height / 2);
        let tip = if self.resources { 4 } else { -4 };
        let base = |y| Point { x: x - tip, y };
        canvas.triangle([Point { x: x + tip, y }, base(y - 6), base(y + 6)], TEXT);
    }

    /// A triangle with its tip exactly at the pointer position.
    fn draw_cursor(&self, canvas: &mut Canvas) {
        let tip = self.pointer;
        let triangle = |inset: i32| {
            // The slanted side needs more distance to get a border of the same width.
            let (left, bottom) = (tip.x + inset, tip.y + CURSOR_HEIGHT - inset);
            [
                Point { x: left, y: tip.y + 3 * inset },
                Point { x: left, y: bottom },
                Point { x: tip.x + CURSOR_WIDTH - 2 * inset, y: bottom },
            ]
        };
        canvas.triangle(triangle(0), CURSOR_BORDER);
        canvas.triangle(triangle(1), CURSOR);
    }
}

/// The number is the one to press together with Super.
fn number(index: usize) -> String {
    format!("{} ", index + 1)
}

/// The application menu, in the top left corner. Shows every app there is.
fn show_menu(context: &egui::Context, windows: &mut Windows) -> Option<Action> {
    let mut action = None;
    let area = egui::Area::new(egui::Id::unique("menu")).fixed_pos(egui::Pos2::ZERO);
    area.show(context, |ui| {
        // Flat until the mouse is over it, like the entries next to it.
        ui.visuals_mut().widgets.inactive.weak_bg_fill = egui::Color32::TRANSPARENT;
        let size = egui::vec2(MENU_WIDTH as f32, BAR_HEIGHT as f32);
        let button = egui::Button::new("GuiOS").min_size(size).corner_radius(0.0);
        egui::containers::menu::MenuButton::from_button(button).ui(ui, |ui| {
            for kind in apps::ALL {
                if ui.button(format!("{} {}", kind.icon, kind.name)).clicked() {
                    windows.open(kind);
                    ui.close();
                }
            }
            ui.separator();
            if ui.button(format!("{} Exit", icons::EXIT)).clicked() {
                action = windows.power_off();
                ui.close();
            }
        });
    });
    action
}

#[cfg(test)]
mod tests;
