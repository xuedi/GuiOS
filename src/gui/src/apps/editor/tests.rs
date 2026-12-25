use super::*;
use crate::apps::tests::world;

#[test]
fn a_new_file_needs_a_name_that_is_not_taken() {
    let mut editor = Editor::new(&world(), None, String::new());
    editor.text = "hello".into();
    assert_eq!(editor.save(), None);
    assert_eq!(editor.naming.as_deref(), Some(""));
    for (name, problem) in [
        (" ", Some("Type a name first")),
        ("settings", Some("settings already exists")),
        ("ideas", None),
    ] {
        assert_eq!(editor.save_as(name), None);
        assert_eq!(editor.problem.as_deref(), problem);
        assert_eq!(editor.is_unsaved(), problem.is_some());
    }
    assert_eq!(editor.path, Some("/data/ideas".into()));
    assert_eq!(editor.world.recent.paths(), [Path::new("/data/ideas")]);
}

#[test]
fn a_copy_ends_up_next_to_the_file() {
    let path = Some("/data/Notes/a".into());
    let mut editor = Editor::new(&world(), path, "text".into());
    editor.ask_for_name();
    assert_eq!(editor.naming.as_deref(), Some("a"));
    editor.save_as("b");
    assert_eq!(editor.path, Some("/data/Notes/b".into()));
}

#[test]
fn it_closes_after_saving_only_if_somebody_wanted_that() {
    let mut editor = Editor::new(&world(), None, String::new());
    editor.text = "hello".into();
    editor.ask();
    assert_eq!(editor.save(), None, "it has no name yet");
    assert_eq!(editor.save_as("ideas"), Some(Action::Close));
    editor.text = "hello again".into();
    assert_eq!(editor.save(), None);
    assert!(!editor.is_unsaved());
}

#[test]
fn unsaved_text_is_never_replaced_by_another_file() {
    let mut editor = Editor::new(&world(), None, String::new());
    editor.text = "hello".into();
    assert!(!editor.load(Path::new("/data/settings"), "scale 2"));
    assert_eq!(editor.text, "hello");
    editor.text.clear();
    assert!(editor.load(Path::new("/data/settings"), "scale 2"));
    assert_eq!(editor.text, "scale 2");
}

#[test]
fn the_cursor_is_in_a_line_and_a_column() {
    let places = [0, 2, 3, 5].map(|letters| position("ab\ncd", letters));
    assert_eq!(places, [(1, 1), (1, 3), (2, 1), (2, 3)]);
}
