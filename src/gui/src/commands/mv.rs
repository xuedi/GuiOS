//! Moves or renames a file or folder.

use super::transfer::transfer;
use super::{Command, Output, Session, Takes};

pub const COMMAND: Command = Command {
    name: "mv",
    description: "move or rename a file or folder: mv notes ideas",
    takes: Takes::Path,
    run,
};

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let [from, to] = arguments else { return Output::line("usage: mv <from> <to>") };
    transfer(session, from, to, |files, from, to| files.rename(from, to))
}
