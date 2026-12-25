//! Creates a folder.

use super::{Command, Output, Session, Takes, done};

pub const COMMAND: Command = Command {
    name: "mkdir",
    description: "create a folder: mkdir photos",
    takes: Takes::Folder,
    run,
};

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let [typed] = arguments else { return Output::line("usage: mkdir <folder>") };
    let path = session.path(typed);
    done(&path, session.files.create_folder(&path))
}
