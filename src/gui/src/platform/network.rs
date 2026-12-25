//! The network cards: how they are connected, and what goes through them. The kernel gets
//! the address by itself before it starts the app (`ip=dhcp` in `src/linux/config`).

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::{fs, io, path::Path, time::Instant};

use crate::machine::Network;
use crate::resources::Traffic;

/// Linux has a folder for each network card here.
pub const CARDS: &str = "/sys/class/net";

pub struct NetworkMeter {
    last: Option<Total>,
    at: Instant,
}

/// Bytes since the machine was turned on.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Total {
    received: u64,
    sent: u64,
}

impl NetworkMeter {
    pub fn new() -> Self {
        Self { last: Total::read(Path::new(CARDS)), at: Instant::now() }
    }

    /// The average since the last call, or nothing without a network card.
    pub fn traffic(&mut self) -> Option<Traffic> {
        let (total, now) = (Total::read(Path::new(CARDS)), Instant::now());
        let seconds = (now - self.at).as_secs_f32();
        let last = std::mem::replace(&mut self.last, total);
        self.at = now;
        Some(total?.since(last?, seconds))
    }
}

impl Total {
    /// Of all cards together, except for the one that only leads back to this machine.
    fn read(cards: &Path) -> Option<Self> {
        let mut total = None;
        for card in fs::read_dir(cards).ok()?.flatten() {
            let count = |name: &str| -> Option<u64> {
                let path = card.path().join("statistics").join(name);
                fs::read_to_string(path).ok()?.trim().parse().ok()
            };
            if card.file_name() != "lo"
                && let (Some(received), Some(sent)) = (count("rx_bytes"), count("tx_bytes"))
            {
                let sum = total.get_or_insert(Self { received: 0, sent: 0 });
                sum.received += received;
                sum.sent += sent;
            }
        }
        total
    }

    fn since(self, earlier: Self, seconds: f32) -> Traffic {
        let speed = |now: u64, before: u64| match seconds > 0.0 {
            // It is less than before when a card was removed.
            true => now.saturating_sub(before) as f32 / seconds,
            false => 0.0,
        };
        Traffic {
            received: speed(self.received, earlier.received),
            sent: speed(self.sent, earlier.sent),
        }
    }
}

/// Nothing if there is no network. Never waits.
pub fn connection() -> io::Result<Option<Network>> {
    let read = |path| match fs::read_to_string(path) {
        // A kernel without networking.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        text => text,
    };
    let Some((card, gateway)) = parse_gateway(&read("/proc/net/route")?) else {
        return Ok(None);
    };
    // This sends nothing, but Linux picks the address that it would use.
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect((gateway, 9))?;
    let SocketAddr::V4(address) = socket.local_addr()? else { return Ok(None) };
    let name_server = parse_name_server(&read("/proc/net/pnp")?);
    Ok(Some(Network { card, address: *address.ip(), gateway, name_server }))
}

/// The table begins with a title. Addresses are numbers such as 0202000A for 10.0.2.2.
fn parse_gateway(routes: &str) -> Option<(String, Ipv4Addr)> {
    routes.lines().skip(1).find_map(|line| {
        let mut fields = line.split_whitespace();
        let (card, target, gateway) = (fields.next()?, fields.next()?, fields.next()?);
        let gateway = u32::from_str_radix(gateway, 16).ok()?;
        let is_for_everything = target == "00000000" && gateway != 0;
        is_for_everything.then(|| (card.into(), Ipv4Addr::from(gateway.to_le_bytes())))
    })
}

fn parse_name_server(text: &str) -> Option<Ipv4Addr> {
    text.lines().find_map(|line| line.strip_prefix("nameserver ")?.trim().parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_what_linux_knows_about_the_connection() {
        let routes = "Iface\tDestination\tGateway \tFlags\n\
            eth0\t0002000A\t00000000\t0001\n\
            eth0\t00000000\t0202000A\t0003\n";
        let gateway = Ipv4Addr::new(10, 0, 2, 2);
        assert_eq!(parse_gateway(routes), Some(("eth0".into(), gateway)));
        assert_eq!(parse_gateway(""), None);
        let pnp = "#PROTO: DHCP\nnameserver 10.0.2.3\nbootserver 10.0.2.2\n";
        assert_eq!(parse_name_server(pnp), Some(Ipv4Addr::new(10, 0, 2, 3)));
        assert_eq!(parse_name_server(""), None);
    }

    #[test]
    fn adds_up_all_cards_except_for_the_loopback() {
        let cards = std::env::temp_dir().join(format!("guios-network-{}", std::process::id()));
        fs::create_dir(&cards).unwrap();
        let without = Total::read(&cards);
        for (name, received, sent) in [("lo", 1000, 1000), ("eth0", 5, 7), ("eth1", 10, 20)] {
            let folder = cards.join(name).join("statistics");
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("rx_bytes"), format!("{received}\n")).unwrap();
            fs::write(folder.join("tx_bytes"), format!("{sent}\n")).unwrap();
        }
        let with = Total::read(&cards);
        fs::remove_dir_all(&cards).unwrap();
        assert_eq!(without, None);
        assert_eq!(with, Some(Total { received: 15, sent: 27 }));
        assert_eq!(Total::read(&cards), None, "Linux without a network");
    }

    #[test]
    fn speed_is_per_second() {
        let before = Total { received: 1000, sent: 50 };
        let after = Total { received: 2000, sent: 0 };
        assert_eq!(after.since(before, 0.5), Traffic { received: 2000.0, sent: 0.0 });
        assert_eq!(after.since(before, 0.0), Traffic { received: 0.0, sent: 0.0 });
    }
}
