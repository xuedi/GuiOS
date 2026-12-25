//! Lists all commands.

use super::{ALL, Command, Output, Session, Takes};
use crate::text::plain;

pub const COMMAND: Command =
    Command { name: "help", description: "list all commands", takes: Takes::Nothing, run };

fn run(_: &mut Session, _: &[&str]) -> Output {
    let width = ALL.iter().map(|command| command.name.len()).max().unwrap_or(0);
    let line = |command: &Command| format!("{:width$}  {}", command.name, command.description);
    Output { lines: ALL.iter().map(line).map(plain).collect(), ..Output::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{run_line, text};

    #[test]
    fn help_lists_every_command() {
        let lines = text(&run_line("help"));
        assert_eq!(lines.len(), ALL.len());
        for (line, command) in lines.iter().zip(ALL) {
            assert!(line.starts_with(command.name) && line.ends_with(command.description));
        }
    }
}
