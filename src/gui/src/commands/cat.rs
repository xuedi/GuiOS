//! Shows a text file.

use super::{Command, Output, Session, Takes, failed};
use crate::files::read_text;
use crate::text::plain;

pub const COMMAND: Command =
    Command { name: "cat", description: "show a text file: cat settings", takes: Takes::Path, run };

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let [typed] = arguments else { return Output::line("usage: cat <file>") };
    let path = session.path(typed);
    match read_text(&*session.files, &path) {
        Ok(text) => {
            let lines = text.lines().map(|line| plain(line.replace('\t', "    "))).collect();
            Output { lines, ..Output::default() }
        }
        Err(error) => failed(&path, &error),
    }
}
