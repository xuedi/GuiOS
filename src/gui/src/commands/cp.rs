//! Copies a file.

use super::transfer::transfer;
use super::{Command, Output, Session, Takes};

pub const COMMAND: Command =
    Command { name: "cp", description: "copy a file: cp notes photos", takes: Takes::Path, run };

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let [from, to] = arguments else { return Output::line("usage: cp <file> <to>") };
    transfer(session, from, to, |files, from, to| files.copy(from, to))
}
