//! The commands that can be typed in the terminal, one per file. To add one: write a file
//! with a `COMMAND` and list it in `ALL`.

mod cat;
mod cd;
mod clear;
mod complete;
mod config;
mod cp;
mod df;
mod dmesg;
mod edit;
mod exit;
mod help;
mod ll;
mod mkdir;
mod mv;
mod net;
mod ping;
mod ps;
mod rm;
mod transfer;

use std::io;
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::apps::Action;
use crate::files::{Files, reason};
use crate::machine::Machine;
use crate::settings::Settings;
use crate::text::{Line, plain};

/// What the commands work with.
pub struct Session {
    files: Rc<dyn Files>,
    machine: Rc<dyn Machine>,
    /// Paths that do not begin with a slash start here.
    pub folder: PathBuf,
    /// The current ones; an `Action` changes them.
    pub settings: Settings,
    /// What still works in the background, and sends lines to print.
    running: Vec<Receiver<Line>>,
}

struct Command {
    name: &'static str,
    description: &'static str,
    takes: Takes,
    /// Gets the words after the name.
    run: fn(&mut Session, &[&str]) -> Output,
}

/// What can follow the name of a command, to complete it while typing.
enum Takes {
    Nothing,
    Path,
    Folder,
    OneOf(&'static [&'static str]),
}

/// What a command leaves behind: lines to print and something for the app to do.
#[derive(Debug, Default, PartialEq)]
pub struct Output {
    pub lines: Vec<Line>,
    pub action: Option<Action>,
    /// Remove everything that is in the terminal.
    pub clear: bool,
}

impl Output {
    fn line(text: impl Into<String>) -> Self {
        Self { lines: vec![plain(text)], ..Self::default() }
    }
}

/// In the order of `help`.
const ALL: &[Command] = &[
    help::COMMAND,
    ll::COMMAND,
    cd::COMMAND,
    cat::COMMAND,
    edit::COMMAND,
    mkdir::COMMAND,
    cp::COMMAND,
    mv::COMMAND,
    rm::COMMAND,
    df::COMMAND,
    ps::COMMAND,
    dmesg::COMMAND,
    net::COMMAND,
    ping::COMMAND,
    clear::COMMAND,
    config::COMMAND,
    exit::COMMAND,
];

impl Session {
    /// Starts in the folder with everything that is remembered.
    pub fn new(files: Rc<dyn Files>, machine: Rc<dyn Machine>) -> Self {
        let (folder, settings) = ("/data".into(), Settings::default());
        Self { files, machine, folder, settings, running: Vec::new() }
    }

    /// Run what was typed. An empty line does nothing.
    pub fn run(&mut self, input: &str) -> Output {
        let words: Vec<&str> = input.split_whitespace().collect();
        let Some((&name, arguments)) = words.split_first() else {
            return Output::default();
        };
        match ALL.iter().find(|command| command.name == name) {
            Some(command) => (command.run)(self, arguments),
            None => Output::line(format!("unknown command: {name} (try help)")),
        }
    }

    /// Whether there may be more to print later.
    pub fn is_running(&self) -> bool {
        !self.running.is_empty()
    }

    /// What commands in the background had to say since the last call. Never waits.
    pub fn progress(&mut self) -> Vec<Line> {
        let mut lines = Vec::new();
        self.running.retain(|receiver| {
            loop {
                match receiver.try_recv() {
                    Ok(line) => lines.push(line),
                    Err(error) => return error == TryRecvError::Empty,
                }
            }
        });
        lines
    }

    /// The full path, without any "." and "..".
    fn path(&self, typed: &str) -> PathBuf {
        let mut path = PathBuf::new();
        for part in self.folder.join(typed).components() {
            match part {
                Component::CurDir => {}
                // Above the topmost folder there is only itself.
                Component::ParentDir => {
                    path.pop();
                }
                _ => path.push(part),
            }
        }
        path
    }
}

fn failed(path: &Path, error: &io::Error) -> Output {
    Output::line(format!("{}: {}", path.display(), reason(error)))
}

/// Nothing to say if it worked.
fn done(path: &Path, result: io::Result<()>) -> Output {
    result.map_or_else(|error| failed(path, &error), |()| Output::default())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::files::tests::Example;
    use crate::machine;

    pub fn session() -> Session {
        Session::new(Rc::new(Example), Rc::new(machine::tests::Example))
    }

    pub fn run_line(input: &str) -> Output {
        session().run(input)
    }

    pub fn text(output: &Output) -> Vec<String> {
        let text = |line: &Line| line.iter().map(|(text, _)| text.as_str()).collect();
        output.lines.iter().map(text).collect()
    }

    #[test]
    fn unknown_commands_are_reported_and_empty_lines_ignored() {
        assert_eq!(text(&run_line("nope")), ["unknown command: nope (try help)"]);
        assert_eq!(run_line("  "), Output::default());
    }
}
