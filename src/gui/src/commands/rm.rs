//! Removes files and folders. There is no way to undo it.

use std::io::{self, ErrorKind};

use super::{Command, Output, Session, Takes, done, failed};

pub const COMMAND: Command = Command {
    name: "rm",
    description: "remove for good: rm notes, or a folder: rm -r photos",
    takes: Takes::Path,
    run,
};

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let (typed, with_content) = match arguments {
        ["-r", path] => (path, true),
        [path] if *path != "-r" => (path, false),
        _ => return Output::line("usage: rm <file>, or rm -r <folder>"),
    };
    let path = session.path(typed);
    match session.files.remove(&path, with_content) {
        Err(error) if error.kind() == ErrorKind::IsADirectory => {
            let error = "is a folder, remove it with everything in it: rm -r";
            failed(&path, &io::Error::other(error))
        }
        result => done(&path, result),
    }
}
