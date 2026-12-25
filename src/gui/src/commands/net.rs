//! Shows how the machine is connected.

use super::{Command, Output, Session, Takes};
use crate::files::reason;
use crate::listing::GREY;
use crate::text::PLAIN;

pub const COMMAND: Command =
    Command { name: "net", description: "show the network connection", takes: Takes::Nothing, run };

fn run(session: &mut Session, _: &[&str]) -> Output {
    let network = match session.machine.network() {
        Ok(Some(network)) => network,
        Ok(None) => return Output::line("there is no network"),
        Err(error) => return Output::line(format!("network: {}", reason(&error))),
    };
    let line =
        |(label, value): (&str, String)| vec![(format!("{label:<13}"), GREY), (value, PLAIN)];
    let names = network.name_server.map_or("none".into(), |address| address.to_string());
    let facts = [
        ("card", network.card),
        ("address", network.address.to_string()),
        ("gateway", network.gateway.to_string()),
        ("name server", names),
    ];
    Output { lines: facts.into_iter().map(line).collect(), ..Output::default() }
}

#[cfg(test)]
mod tests {
    use crate::commands::tests::{run_line, text};

    #[test]
    fn shows_all_addresses() {
        let expected = [
            "card         eth0",
            "address      10.0.2.15",
            "gateway      10.0.2.2",
            "name server  none",
        ];
        assert_eq!(text(&run_line("net")), expected);
    }
}
