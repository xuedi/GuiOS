//! Empties the terminal.

use super::{Command, Output, Session, Takes};

pub const COMMAND: Command =
    Command { name: "clear", description: "empty the terminal", takes: Takes::Nothing, run };

fn run(_: &mut Session, _: &[&str]) -> Output {
    Output { clear: true, ..Output::default() }
}
