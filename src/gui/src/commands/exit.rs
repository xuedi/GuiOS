//! Turns GuiOS off.

use super::{Command, Output, Session, Takes};
use crate::apps::Action;

pub const COMMAND: Command =
    Command { name: "exit", description: "shut down", takes: Takes::Nothing, run };

fn run(_: &mut Session, _: &[&str]) -> Output {
    Output { action: Some(Action::PowerOff), ..Output::default() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::run_line;

    #[test]
    fn exit_powers_off() {
        assert_eq!(run_line(" exit ").action, Some(Action::PowerOff));
    }
}
