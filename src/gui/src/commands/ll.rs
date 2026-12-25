//! Lists files.

use std::io::ErrorKind;

use super::{Command, Output, Session, Takes, failed};
use crate::listing;

pub const COMMAND: Command =
    Command { name: "ll", description: "list files: ll /dev", takes: Takes::Path, run };

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let typed = match arguments {
        [] => ".",
        [path] => path,
        _ => return Output::line("usage: ll [folder or file]"),
    };
    let path = session.path(typed);
    let lines = match session.files.folder(&path) {
        Err(error) if error.kind() == ErrorKind::NotADirectory => {
            session.files.file(&path).map(|entry| listing::lines(&[entry]))
        }
        entries => entries.map(listing::list),
    };
    match lines {
        Ok(lines) => Output { lines, ..Output::default() },
        Err(error) => failed(&path, &error),
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::tests::{session, text};

    #[test]
    fn ll_lists_folders_and_single_files() {
        let mut session = session();
        let mut names = |input| -> Vec<String> {
            let lines = text(&session.run(input));
            lines.iter().map(|line| line.rsplit(' ').next().unwrap().into()).collect()
        };
        assert_eq!(names("ll"), ["Notes", "settings"]);
        assert_eq!(names("ll /"), ["data"]);
        assert_eq!(names("ll settings"), ["settings"]);
        assert_eq!(names("ll Notes"), [""; 0]);
        assert_eq!(text(&session.run("ll nope")), ["/data/nope: does not exist"]);
    }
}
