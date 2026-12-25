//! Opens a text file in the editor.

use std::io::ErrorKind;

use super::{Command, Output, Session, Takes, failed};
use crate::apps::Action;
use crate::files::read_text;

pub const COMMAND: Command = Command {
    name: "edit",
    description: "change a text file or write a new one: edit notes",
    takes: Takes::Path,
    run,
};

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let [typed] = arguments else { return Output::line("usage: edit <file>") };
    let path = session.path(typed);
    if let Err(error) = session.files.can_change(&path) {
        return failed(&path, &error);
    }
    let text = match read_text(&*session.files, &path) {
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return failed(&path, &error),
        Ok(text) => text,
    };
    Output { action: Some(Action::Edit(path, text)), ..Output::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::run_line;

    #[test]
    fn edit_opens_existing_and_new_files() {
        let edit = |input| run_line(input).action;
        assert_eq!(
            edit("edit settings"),
            Some(Action::Edit("/data/settings".into(), "scale 2".into()))
        );
        assert_eq!(edit("edit new"), Some(Action::Edit("/data/new".into(), String::new())));
        assert_eq!(edit("edit"), None);
    }
}
