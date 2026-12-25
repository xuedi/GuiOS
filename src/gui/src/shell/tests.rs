use std::time::Duration;

use super::*;
use crate::apps::tests::world;

/// Starts with a terminal as window 1.
struct Test {
    shell: Shell,
    now: Instant,
}

impl Test {
    fn new() -> Self {
        let mut test = Self { shell: Shell::new(1280, 800, world()), now: Instant::now() };
        test.draw();
        test
    }

    /// Draws a few frames, so that egui is done with fading things in. Returns the last
    /// thing that was wanted.
    fn draw(&mut self) -> Option<Action> {
        let status =
            Status { left: String::new(), middle: "12:00:00".into(), right: String::new() };
        let mut action = None;
        for _ in 0..20 {
            self.now += Duration::from_millis(16);
            let mut canvas = Canvas::new(1280, 800);
            let resources = Resources::new(self.now);
            action = self.shell.draw(&mut canvas, &status, &resources, self.now).or(action);
        }
        action
    }

    fn click(&mut self, x: i32, y: i32) -> Option<Action> {
        let at = Point { x, y };
        let mut action = None;
        for event in
            [PointerEvent::Moved(at), PointerEvent::Pressed(at), PointerEvent::Released(at)]
        {
            let handled = self.shell.handle(Event::Pointer(event));
            action = action.or(handled).or(self.draw());
        }
        action
    }

    /// Clicks into a window, at a distance from its top left corner.
    fn click_in(&mut self, id: &str, x: i32, y: i32) -> Option<Action> {
        let corner = self.shell.ui.window_corner(id);
        self.click(corner.0 as i32 + x, corner.1 as i32 + y)
    }

    fn open(&mut self, name: &str) {
        self.shell.windows.open(apps::ALL.iter().find(|kind| kind.name == name).unwrap());
        // egui only looks after some input.
        self.shell.handle(Event::Pointer(PointerEvent::Moved(self.shell.pointer)));
        self.draw();
    }

    fn key(&mut self, key: Key) -> Option<Action> {
        let action = self.shell.handle(Event::Key(key));
        self.draw().or(action)
    }

    fn enter(&mut self, line: &str) -> Option<Action> {
        for char in line.chars() {
            self.shell.handle(Event::Key(Key::Char(char)));
        }
        self.key(Key::Enter)
    }

    /// The titles; the active one is in brackets and minimized ones have a minus.
    fn entries(&self) -> String {
        let windows = &self.shell.windows;
        let entries = windows.entries().into_iter().enumerate().map(|(index, entry)| {
            match (entry.active, windows.is_minimized(index)) {
                (true, _) => format!("[{}]", entry.title),
                (_, true) => format!("-{}", entry.title),
                _ => entry.title,
            }
        });
        entries.collect::<Vec<_>>().join(" ")
    }
}

#[test]
fn everything_moves_with_the_scale() {
    let mut test = Test::new();
    let shell = &mut test.shell;
    assert_eq!(shell.scale, 1.0);
    shell.pointer = Point { x: 640, y: 400 };
    shell.set_scale(2.0);
    assert_eq!((shell.width, shell.height), (640, 400));
    assert_eq!(shell.pointer, Point { x: 320, y: 200 });
    // The entry of the terminal.
    let at = Point { x: 2 * MENU_WIDTH + 1, y: 2 * BAR_HEIGHT - 1 };
    shell.handle(Event::Pointer(PointerEvent::Pressed(at)));
    assert_eq!(test.entries(), "-Terminal");
}

#[test]
fn a_4k_screen_starts_larger() {
    assert_eq!(Shell::new(3840, 2160, world()).scale, 1.5);
}

#[test]
fn a_click_on_an_entry_minimizes_the_window_and_brings_it_back() {
    let mut test = Test::new();
    test.open("Files");
    let entries = test.shell.entries();
    assert_eq!(test.entries(), "Terminal [Files]");
    test.click(entries[1].x + 5, 5);
    assert_eq!(test.entries(), "[Terminal] -Files");
    test.click(entries[1].x + 5, 5);
    assert_eq!(test.entries(), "Terminal [Files]");
    test.click(entries[0].x + 5, 5);
    assert_eq!(test.entries(), "[Terminal] Files");
    test.click(entries[1].x + entries[1].width + 5, 5);
    assert_eq!(test.entries(), "[Terminal] Files", "nothing is there");
}

#[test]
fn entries_stay_left_of_the_arrow() {
    let mut test = Test::new();
    for _ in 0..30 {
        test.shell.windows.open(&apps::TERMINAL);
    }
    let last = *test.shell.entries().last().unwrap();
    assert!(last.width > 0 && last.x + last.width <= test.shell.arrow_area().x);
    test.draw();
}

#[test]
fn windows_have_buttons_to_minimize_and_close_them() {
    let mut test = Test::new();
    test.open("Files");
    // The window is 640 wide.
    test.click_in("window 2", 640 - 73, 16);
    assert_eq!(test.entries(), "[Terminal] -Files");
    test.key(Key::Window(1));
    assert_eq!(test.entries(), "Terminal [Files]");
    test.click_in("window 2", 640 - 17, 16);
    assert_eq!(test.entries(), "[Terminal]");
}

#[test]
fn a_maximized_window_goes_back_to_where_it_was() {
    let mut test = Test::new();
    test.open("Files");
    let before = test.shell.ui.window_corner("window 2");
    // Next to the button that closes the window.
    test.click_in("window 2", 640 - 45, 16);
    assert_eq!(test.shell.ui.window_corner("window 2 maximized"), (0.0, BAR_HEIGHT as f32));
    assert_eq!(test.entries(), "Terminal [Files]");

    // Other windows can be above it.
    test.key(Key::Window(0));
    assert_eq!(test.enter("exit"), Some(Action::PowerOff));
    // Outside of the terminal, but in the maximized window.
    test.click(1000, 700);
    assert_eq!(test.entries(), "Terminal [Files]");

    let entry = test.shell.entries()[1].x + 5;
    test.click(entry, 5);
    assert_eq!(test.entries(), "Terminal [Files]");
    assert_eq!(test.shell.ui.window_corner("window 2"), before);
    test.click(1000, 700);
    assert_eq!(test.entries(), "Terminal [Files]", "nothing is there now");
    test.click(entry, 5);
    assert_eq!(test.entries(), "[Terminal] -Files");
}

#[test]
fn typing_continues_when_an_editor_is_maximized() {
    let mut test = Test::new();
    test.enter("edit new");
    test.enter("hello");
    test.click_in("window 2", 640 - 45, 16);
    // Would turn GuiOS off in the terminal.
    assert_eq!(test.enter("exit"), None);
    assert_eq!(test.entries(), "Terminal [new]");
    test.key(Key::Window(0));
    assert_eq!(test.enter("exit"), None, "it is not saved");
}

#[test]
fn keys_go_to_the_window_that_was_clicked() {
    let mut test = Test::new();
    test.open("Files");
    assert_eq!(test.enter("exit"), None);
    // The terminal begins further left.
    test.click_in("window 1", 10, 300);
    assert_eq!(test.entries(), "[Terminal] Files");
    assert_eq!(test.enter("exit"), Some(Action::PowerOff));
}

#[test]
fn the_menu_opens_the_config_window_and_its_slider_changes_the_scale() {
    let mut test = Test::new();
    test.click(30, 10);
    test.click(30, 48);
    assert_eq!(test.entries(), "Terminal [Config]");

    // Somewhere on the slider, which begins right of the label.
    let corner = test.shell.ui.window_corner("window 2");
    let slider = Point { x: corner.0 as i32 + 126, y: corner.1 as i32 + 52 };
    test.shell.handle(Event::Pointer(PointerEvent::Moved(slider)));
    test.shell.handle(Event::Pointer(PointerEvent::Pressed(slider)));
    assert_eq!(test.draw(), None, "not while the button is down");
    test.shell.handle(Event::Pointer(PointerEvent::Released(slider)));
    let Some(Action::Set(Change::Scale(scale))) = test.draw() else {
        panic!("the slider did nothing");
    };
    assert!(scale > 1.0 && scale < 4.0);
}

/// Does what `main.rs` does with a changed setting.
fn apply(test: &mut Test, action: Option<Action>) -> Settings {
    let Some(Action::Set(change)) = action else { panic!("{action:?}") };
    let mut settings = test.shell.settings();
    settings.apply(change);
    test.shell.set(&settings);
    // Without any input.
    test.draw();
    settings
}

#[test]
fn the_sidebar_and_the_bottom_bar_can_be_turned_off() {
    let mut test = Test::new();
    test.open("Config");
    let action = test.click_in("window 2", 20, 105);
    assert!(!apply(&mut test, action).status);
    let action = test.click_in("window 2", 20, 77);
    assert_eq!(
        apply(&mut test, action),
        Settings { scale: Some(1.0), resources: false, status: false }
    );
}

#[test]
fn the_arrow_shows_and_hides_the_sidebar() {
    let mut test = Test::new();
    test.click_in("window 1", 900 - 45, 16);
    let width = |test: &Test| test.shell.ui.window_size("window 1 maximized").0;
    for (shown, expected) in [(false, 1280), (true, 1280 - sidebar::WIDTH)] {
        assert_eq!(width(&test), (2 * 1280 - sidebar::WIDTH - expected) as f32);
        // The arrow is at the end of the top bar, which is as wide as the window.
        let action = test.click(width(&test) as i32 - 10, 5);
        assert_eq!(apply(&mut test, action).resources, shown);
        assert_eq!(width(&test), expected as f32);
    }
}

#[test]
fn a_maximized_window_grows_when_the_bottom_bar_goes_away() {
    let mut test = Test::new();
    test.click_in("window 1", 900 - 45, 16);
    let height = |test: &Test| test.shell.ui.window_size("window 1 maximized").1;
    assert_eq!(height(&test), (800 - 2 * BAR_HEIGHT) as f32);
    test.shell.set(&Settings { status: false, ..Settings::default() });
    test.draw();
    assert_eq!(height(&test), (800 - BAR_HEIGHT) as f32);
}

#[test]
fn the_last_item_of_the_menu_turns_guios_off() {
    let mut test = Test::new();
    let exit = |test: &mut Test| {
        test.click(30, 10);
        test.click(30, 260)
    };
    assert_eq!(exit(&mut test), Some(Action::PowerOff));
    let mut test = Test::new();
    test.enter("edit new");
    test.enter("text");
    test.key(Key::Window(0));
    assert_eq!(exit(&mut test), None, "it is not saved");
    assert_eq!(test.entries(), "Terminal [new]");
}

#[test]
fn a_typed_scale_counts_once_it_is_complete() {
    let mut test = Test::new();
    test.open("Config");
    // The number next to the slider.
    test.click_in("window 2", 193, 56);
    for char in "2.5".chars() {
        assert_eq!(test.key(Key::Char(char)), None);
    }
    assert_eq!(test.key(Key::Enter), Some(Action::Set(Change::Scale(2.5))));
}

#[test]
fn the_terminal_knows_the_settings_and_can_open_the_window() {
    let mut test = Test::new();
    assert_eq!(test.enter("config scale 2"), Some(Action::Set(Change::Scale(2.0))));
    assert_eq!(test.enter("config gui"), None);
    assert_eq!(test.entries(), "Terminal [Config]");
}

#[test]
fn an_editor_gets_the_keys_and_keeps_guios_running_until_it_is_saved() {
    let mut test = Test::new();
    test.enter("edit new");
    assert_eq!(test.entries(), "Terminal [new]");
    // This is text now, not a command.
    assert_eq!(test.enter("exit"), None);
    // Switching works while writing, and the keys go to the terminal then.
    test.key(Key::PreviousWindow);
    assert_eq!(test.entries(), "[Terminal] new");
    assert_eq!(test.enter("exit"), None, "it is not saved");
    assert_eq!(test.entries(), "Terminal [new]");
    // The buttons to close the window and to save, which then also closes it.
    test.click_in("window 2", 640 - 17, 16);
    assert_eq!(test.entries(), "Terminal [new]");
    test.click_in("window 2", 554, 55);
    assert_eq!(test.entries(), "[Terminal]");
    assert_eq!(test.enter("exit"), Some(Action::PowerOff));
}

#[test]
fn the_browser_opens_folders_and_files() {
    let mut test = Test::new();
    test.open("Files");
    let (x, y) = test.shell.ui.window_corner("window 2");
    let double_click = |test: &mut Test, row: i32| {
        let at = Point { x: x as i32 + 60, y: y as i32 + 123 + 26 * row };
        test.shell.handle(Event::Pointer(PointerEvent::Moved(at)));
        for _ in 0..2 {
            test.shell.handle(Event::Pointer(PointerEvent::Pressed(at)));
            test.shell.handle(Event::Pointer(PointerEvent::Released(at)));
            test.draw();
        }
    };
    // Below the folder "Notes".
    double_click(&mut test, 1);
    assert_eq!(test.entries(), "Terminal Files [settings]");
    test.key(Key::Window(1));
    // The folder is empty, so there is nothing to open in it.
    double_click(&mut test, 0);
    double_click(&mut test, 1);
    assert_eq!(test.entries(), "Terminal [Files] settings");
}

#[test]
fn windows_stay_where_they_are_on_the_screen() {
    let mut test = Test::new();
    test.open("Config");
    let mut corner = test.shell.ui.window_corner("window 2");
    for scale in [2.0, 1.5, 1.0] {
        test.shell.set_scale(scale);
        test.draw();
        let after = test.shell.ui.window_corner("window 2");
        let moved = (corner.0 - after.0).abs().max((corner.1 - after.1).abs());
        assert!(moved <= 1.0, "{corner:?} became {after:?} at {scale}");
        corner = after;
    }

    // Changing it while a window is minimized, even twice, makes no difference.
    test.shell.windows.toggle(1);
    for scale in [2.0, 1.5, 1.0] {
        test.shell.set_scale(scale);
        test.draw();
    }
    test.key(Key::Window(1));
    let after = test.shell.ui.window_corner("window 2");
    assert!((after.0 - corner.0).abs() <= 1.0, "{corner:?} became {after:?}");
}

#[test]
fn what_the_user_does_with_windows_is_noted_but_not_on_the_wheel() {
    let world = world();
    let activities = world.activities.clone();
    let mut test = Test { shell: Shell::new(1280, 800, world), now: Instant::now() };
    test.draw();
    let mut seen = activities.since(0).1;
    let mut noted = || {
        let (new, count) = activities.since(seen);
        seen = count;
        assert!(new.iter().all(|activity| activity.visible));
        new.into_iter().map(|activity| activity.short).collect::<Vec<_>>()
    };
    let corner = test.shell.ui.window_corner("window 1");
    let drag = |test: &mut Test, from: Point| {
        for event in [
            PointerEvent::Moved(from),
            PointerEvent::Pressed(from),
            PointerEvent::Moved(Point { x: from.x + 40, y: from.y + 30 }),
            PointerEvent::Released(Point { x: from.x + 40, y: from.y + 30 }),
        ] {
            test.shell.handle(Event::Pointer(event));
            test.draw();
        }
    };
    let at = |x, y| Point { x: corner.0 as i32 + x, y: corner.1 as i32 + y };
    drag(&mut test, at(100, 12));
    assert_eq!(noted(), ["Terminal moved"]);
    let size = test.shell.ui.window_size("window 1");
    drag(&mut test, at(40 + size.0 as i32, 30 + size.1 as i32));
    assert_eq!(noted(), ["Terminal resized"]);
    test.click(600, 750);
    assert_eq!(noted(), [""; 0]);
    let entry = test.shell.entries()[0];
    test.click(entry.x + 5, 5);
    assert_eq!(noted(), ["Terminal minimized"]);
}

#[test]
fn an_editor_keeps_its_size_and_lets_go_of_the_keys() {
    let mut test = Test::new();
    test.open("Editor");
    let size = test.shell.ui.window_size("window 2");
    test.enter("some text");
    for _ in 0..10 {
        test.shell.ui.refresh();
        test.draw();
    }
    assert_eq!(test.shell.ui.window_size("window 2"), size);
    // The buttons to close the window, and then to close it without saving.
    test.click_in("window 2", 640 - 17, 16);
    test.click_in("window 2", 270, 88);
    assert_eq!(test.entries(), "[Terminal]");
    test.enter("config gui");
    assert_eq!(test.entries(), "Terminal [Config]");
}

#[test]
fn print_takes_a_screenshot_even_while_typing() {
    let mut test = Test::new();
    assert!(matches!(test.key(Key::Screenshot), Some(Action::Screenshot)));
    // The text of the editor has the keys.
    test.open("Editor");
    assert!(matches!(test.key(Key::Screenshot), Some(Action::Screenshot)));
}
