//! Shows the messages of the Linux kernel.

use std::path::Path;

use super::{Command, Output, Session, Takes, failed};
use crate::listing::{GREEN, RED, YELLOW};
use crate::machine::Message;
use crate::text::PLAIN;

pub const COMMAND: Command = Command {
    name: "dmesg",
    description: "show the messages of the Linux kernel",
    takes: Takes::Nothing,
    run,
};

fn run(session: &mut Session, _: &[&str]) -> Output {
    let messages = match session.machine.messages() {
        Ok(messages) => messages,
        Err(error) => return failed(Path::new("/dev/kmsg"), &error),
    };
    let line = |message: &Message| {
        let color = match message.level {
            0..=3 => RED,
            4 => YELLOW,
            _ => PLAIN,
        };
        vec![(format!("{:>10.3}  ", message.time), GREEN), (message.text.clone(), color)]
    };
    Output { lines: messages.iter().map(line).collect(), ..Output::default() }
}

#[cfg(test)]
mod tests {
    use crate::commands::tests::{run_line, text};

    #[test]
    fn shows_time_and_text() {
        assert_eq!(text(&run_line("dmesg")), ["     1.500  hello"]);
    }
}
