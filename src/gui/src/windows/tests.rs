use super::*;
use crate::apps::tests::world;

/// One letter for each window: the active one is large, minimized ones are "_".
fn look(windows: &Windows) -> String {
    let letter = |(index, entry): (usize, Entry)| match entry {
        _ if windows.is_minimized(index) => "_".into(),
        Entry { active: true, title, .. } => title[..1].to_uppercase(),
        Entry { title, .. } => title[..1].to_lowercase(),
    };
    windows.entries().into_iter().enumerate().map(letter).collect()
}

fn windows() -> Windows {
    let mut windows = Windows::new(world());
    for name in ["Terminal", "Files", "Config"] {
        windows.open(apps::ALL.iter().find(|kind| kind.name == name).unwrap());
    }
    windows
}

#[test]
fn steps_go_around_the_ends_and_skip_minimized_windows() {
    let mut windows = windows();
    assert_eq!(look(&windows), "tfC");
    windows.step(true);
    assert_eq!(look(&windows), "Tfc");
    windows.step(false);
    assert_eq!(look(&windows), "tfC");
    windows.activate(1);
    windows.toggle(1);
    assert_eq!(look(&windows), "t_C", "back to the one before");
    windows.step(false);
    assert_eq!(look(&windows), "T_c");
    windows.activate(1);
    assert_eq!(look(&windows), "tFc");
    windows.activate(9);
    assert_eq!(look(&windows), "tFc", "there is no such window");
}

#[test]
fn everything_can_be_minimized_and_comes_back() {
    let mut windows = windows();
    for index in [2, 1, 0] {
        windows.activate(index);
        windows.toggle(index);
    }
    assert_eq!(look(&windows), "___");
    assert_eq!(windows.key(Key::Enter, &Settings::default()), None);
    windows.step(true);
    assert_eq!(look(&windows), "T__");
    Windows::new(world()).step(true);
    Windows::new(world()).step(false);
}

#[test]
fn some_apps_have_only_one_window() {
    let mut windows = windows();
    windows.activate(0);
    windows.open(&apps::CONFIG);
    assert_eq!(look(&windows), "tfC");
    windows.open(&apps::TERMINAL);
    assert_eq!(look(&windows), "tfcT");
}

#[test]
fn a_file_is_only_opened_once() {
    let mut windows = windows();
    let edit = |path: &str| Action::Edit(path.into(), "text".into());
    assert_eq!(windows.carry_out(1, edit("/data/settings")), None);
    windows.activate(0);
    assert_eq!(windows.carry_out(1, edit("/data/settings")), None);
    assert_eq!(look(&windows), "tfcS");
    // Picked in an editor that has nothing to lose.
    assert_eq!(windows.carry_out(4, edit("/data/other")), None);
    assert_eq!(look(&windows), "tfcO");
}
