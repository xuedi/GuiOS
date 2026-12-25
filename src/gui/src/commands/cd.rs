//! Goes to another folder.

use super::{Command, Output, Session, Takes, failed};

pub const COMMAND: Command =
    Command { name: "cd", description: "go to another folder: cd /dev", takes: Takes::Folder, run };

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let typed = match arguments {
        [] => "/data",
        [path] => path,
        _ => return Output::line("usage: cd [folder]"),
    };
    let path = session.path(typed);
    match session.files.folder(&path) {
        Ok(_) => {
            session.folder = path;
            Output::default()
        }
        Err(error) => failed(&path, &error),
    }
}

#[cfg(test)]
mod tests {
    use crate::commands::tests::{session, text};

    #[test]
    fn cd_changes_where_paths_begin() {
        let mut session = session();
        let mut cd = |to: &str| {
            session.run(&format!("cd {to}"));
            session.folder.to_str().unwrap().to_string()
        };
        assert_eq!(cd("Notes"), "/data/Notes");
        assert_eq!(cd("../.."), "/");
        assert_eq!(cd(".."), "/");
        assert_eq!(cd("./data/Notes/"), "/data/Notes");
        assert_eq!(cd("nope"), "/data/Notes");
        assert_eq!(cd(""), "/data");
        assert_eq!(text(&session.run("cd settings")), ["/data/settings: is not a folder"]);
    }
}
