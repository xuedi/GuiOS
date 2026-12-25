//! Asks another machine for an answer, with the protocol ICMP.

use std::io;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, ToSocketAddrs};
use std::os::fd::OwnedFd;
use std::sync::atomic::{AtomicU16, Ordering::Relaxed};
use std::thread;
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::net::sockopt::{Timeout, set_socket_timeout};
use rustix::net::{
    AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType, ipproto, recv, sendto,
    socket_with,
};

use crate::machine::{Ping, Report};

const COUNT: u16 = 4;
const PAUSE: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(2);

/// Kinds of messages.
const REQUEST: u8 = 8;
const ANSWER: u8 = 0;

/// Runs in the background until everything is reported, or nobody listens any more.
pub fn start(host: &str, report: Report) {
    let host = host.to_string();
    thread::spawn(move || {
        if let Err(error) = run(&host, &report) {
            report(Ping::Failed(error));
        }
    });
}

fn run(host: &str, report: &Report) -> io::Result<()> {
    let Some(address) = look_up(host) else {
        report(Ping::Unknown);
        return Ok(());
    };
    if !report(Ping::Found(address)) {
        return Ok(());
    }
    let flags = SocketFlags::CLOEXEC;
    let socket = socket_with(AddressFamily::INET, SocketType::RAW, flags, Some(ipproto::ICMP))?;
    // Tells the answers for several pings apart.
    static NEXT: AtomicU16 = AtomicU16::new(1);
    let id = NEXT.fetch_add(1, Relaxed);
    for number in 0..COUNT {
        let start = Instant::now();
        let to = SocketAddrV4::new(address, 0);
        sendto(&socket, &request(id, number), SendFlags::empty(), &to)?;
        let result = match wait(&socket, id, number, start + PATIENCE)? {
            true => Ping::Answer(start.elapsed()),
            false => Ping::Silence,
        };
        if !report(result) {
            return Ok(());
        }
        if number + 1 < COUNT {
            thread::sleep(PAUSE.saturating_sub(start.elapsed()));
        }
    }
    Ok(())
}

/// Asks the name server, unless it already is an address.
fn look_up(host: &str) -> Option<Ipv4Addr> {
    (host, 0).to_socket_addrs().ok()?.find_map(|address| match address {
        SocketAddr::V4(address) => Some(*address.ip()),
        SocketAddr::V6(_) => None,
    })
}

/// Whether the answer came in time.
fn wait(socket: &OwnedFd, id: u16, number: u16, end: Instant) -> io::Result<bool> {
    let mut buffer = [0; 1500];
    loop {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(false);
        }
        // Zero would mean to wait forever.
        set_socket_timeout(socket, Timeout::Recv, Some(left.max(Duration::from_millis(1))))?;
        match recv(socket, &mut buffer, RecvFlags::empty()) {
            // Everything that arrives with this protocol comes here, not only the answers to this ping.
            Ok((_, length)) if is_answer(&buffer[..length.min(1500)], id, number) => {
                return Ok(true);
            }
            Ok(_) | Err(Errno::AGAIN | Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

fn request(id: u16, number: u16) -> [u8; 8] {
    let [i, d] = id.to_be_bytes();
    let [n, r] = number.to_be_bytes();
    let mut message = [REQUEST, 0, 0, 0, i, d, n, r];
    let sum = checksum(&message).to_be_bytes();
    message[2..4].copy_from_slice(&sum);
    message
}

/// The sum of a correct message, including its checksum, is 0.
fn checksum(message: &[u8]) -> u16 {
    let pairs = message.chunks(2).map(|pair| [pair[0], *pair.get(1).unwrap_or(&0)]);
    let mut sum: u32 = pairs.map(|pair| u32::from(u16::from_be_bytes(pair))).sum();
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// Packets begin with a header of the protocol IP, whose length is in its first byte.
fn is_answer(packet: &[u8], id: u16, number: u16) -> bool {
    let header = packet.first().map_or(0, |first| usize::from(first & 0xf) * 4);
    let [i, d] = id.to_be_bytes();
    let [n, r] = number.to_be_bytes();
    packet.get(header..).is_some_and(|message| {
        message.len() >= 8
            && message[..2] == [ANSWER, 0]
            && message[4..8] == [i, d, n, r]
            && checksum(message) == 0
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_right_answer_counts() {
        let request = request(0x1234, 3);
        assert_eq!(checksum(&request), 0);
        assert_eq!(request, [8, 0, 0xe5, 0xc8, 0x12, 0x34, 0, 3]);

        let mut packet = vec![0x45; 20];
        packet.extend([0, 0, 0xed, 0xc8, 0x12, 0x34, 0, 3]);
        assert!(is_answer(&packet, 0x1234, 3));
        assert!(!is_answer(&packet, 0x1234, 4));
        assert!(!is_answer(&packet, 0x1235, 3));
        for length in 0..packet.len() {
            assert!(!is_answer(&packet[..length], 0x1234, 3));
        }
        packet[27] = 4;
        assert!(!is_answer(&packet, 0x1234, 4), "it is damaged");
    }

    #[test]
    fn an_address_needs_no_name_server() {
        assert_eq!(look_up("10.0.2.2"), Some(Ipv4Addr::new(10, 0, 2, 2)));
    }
}
