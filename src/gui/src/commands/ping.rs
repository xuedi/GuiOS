//! Asks another machine for an answer, to see whether the network works.

use std::sync::mpsc::channel;

use super::{Command, Output, Session, Takes};
use crate::files::reason;
use crate::listing::{GREEN, YELLOW};
use crate::machine::Ping;
use crate::text::{Line, PLAIN, plain};

pub const COMMAND: Command = Command {
    name: "ping",
    description: "see whether another machine answers: ping kernel.org",
    takes: Takes::Nothing,
    run,
};

fn run(session: &mut Session, arguments: &[&str]) -> Output {
    let [host] = arguments else {
        return Output::line("usage: ping <name or address>");
    };
    let (sender, receiver) = channel();
    let name = host.to_string();
    let report = move |ping| sender.send(line(&name, ping)).is_ok();
    session.machine.ping(host, Box::new(report));
    session.running.push(receiver);
    Output::default()
}

fn line(host: &str, ping: Ping) -> Line {
    match ping {
        Ping::Found(address) => plain(format!("{host} is {address}")),
        Ping::Answer(time) => {
            let time = format!("{:.1} ms", time.as_secs_f64() * 1000.0);
            vec![("answer after ".into(), PLAIN), (time, GREEN)]
        }
        Ping::Silence => vec![("no answer".into(), YELLOW)],
        Ping::Unknown => plain(format!("{host}: cannot find its address")),
        Ping::Failed(error) => plain(format!("{host}: {}", reason(&error))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tests::{session, text};

    #[test]
    fn the_answers_come_later() {
        let mut session = session();
        assert_eq!(session.run("ping example"), Output::default());
        assert!(session.is_running());
        let lines = session.progress();
        let expected = ["example is 10.0.2.2", "answer after 1.5 ms", "no answer"];
        assert_eq!(text(&Output { lines, ..Output::default() }), expected);
        assert!(!session.is_running());
        assert_eq!(text(&session.run("ping")), ["usage: ping <name or address>"]);
    }
}
