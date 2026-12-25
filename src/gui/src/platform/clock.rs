//! Sets the clock with the help of a server on the internet, with the protocol NTP.

use std::io;
use std::net::{Ipv4Addr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustix::time::{ClockId, Timespec, clock_settime};

use crate::machine::{ClockSet, ServerTime};

/// Stands for thousands of servers, of which it picks some nearby.
const SERVER: (&str, u16) = ("pool.ntp.org", 123);
const PATIENCE: Duration = Duration::from_secs(4);
/// NTP counts seconds from 1900, everybody else from 1970.
const FROM_1900: u64 = 2_208_988_800;
/// Version 4, and that this is the side that asks.
const REQUEST: u8 = 0x23;

/// Returns at once and does everything in the background.
pub fn start(done: ClockSet) {
    thread::spawn(move || done(set()));
}

fn set() -> io::Result<ServerTime> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket
        .connect(SERVER)
        .map_err(|_| io::Error::other(format!("found no way to {}", SERVER.0)))?;
    let server = socket.peer_addr()?.ip();
    socket.set_read_timeout(Some(PATIENCE))?;
    let mut request = [0; 48];
    request[0] = REQUEST;
    let (sent, start) = (now()?, Instant::now());
    request[40..].copy_from_slice(&sent.to_be_bytes());
    socket.send(&request)?;
    let mut answer = [0; 48];
    let length = socket
        .recv(&mut answer)
        .map_err(|_| io::Error::other(format!("no answer from {server}")))?;
    let received = sent.wrapping_add(to_ntp(start.elapsed()));
    let behind = behind(&answer[..length], sent, received)
        .ok_or_else(|| io::Error::other(format!("strange answer from {server}")))?;

    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?;
    let right = time.as_secs_f64() + behind;
    let time = Duration::try_from_secs_f64(right).map_err(io::Error::other)?;
    let time = Timespec::try_from(time).map_err(io::Error::other)?;
    clock_settime(ClockId::Realtime, time)?;
    Ok(ServerTime { server, behind })
}

/// Seconds since 1900 in the upper half, and parts of a second in the lower one.
fn now() -> io::Result<u64> {
    let time = SystemTime::now().duration_since(UNIX_EPOCH).map_err(io::Error::other)?;
    Ok(to_ntp(time).wrapping_add(FROM_1900 << 32))
}

fn to_ntp(time: Duration) -> u64 {
    (time.as_secs() << 32) | ((u64::from(time.subsec_nanos()) << 32) / 1_000_000_000)
}

/// Seconds that have to be added to the clock of GuiOS, by which these were sent and received at the
/// given times. Nothing if the answer is not usable.
fn behind(answer: &[u8], sent: u64, received: u64) -> Option<f64> {
    let time = |at: usize| Some(u64::from_be_bytes(answer.get(at..at + 8)?.try_into().ok()?));
    let (warning, kind, layer) = (answer.first()? >> 6, answer[0] & 7, *answer.get(1)?);
    // The server itself has to know the time, and this has to be the answer to this question.
    if warning == 3 || kind != 4 || !(1..16).contains(&layer) || time(24)? != sent {
        return None;
    }
    // It takes some time to get there and back, probably the same.
    let seconds = |to: u64, from: u64| to.wrapping_sub(from) as i64 as f64 / 2f64.powi(32);
    Some((seconds(time(32)?, sent) + seconds(time(40)?, received)) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_there_and_back_does_not_count() {
        let second = 1u64 << 32;
        let sent = 4_000_000_000 * second;
        let mut answer = [0; 48];
        (answer[0], answer[1]) = (0x24, 2);
        answer[24..32].copy_from_slice(&sent.to_be_bytes());
        // It is 10 seconds later there, and each way takes one second.
        answer[32..40].copy_from_slice(&(sent + 11 * second).to_be_bytes());
        answer[40..48].copy_from_slice(&(sent + 11 * second).to_be_bytes());
        assert_eq!(behind(&answer, sent, sent + 2 * second), Some(10.0));
        // An answer to somebody else, one that is too short and a server without the time.
        assert_eq!(behind(&answer, sent + 1, sent + 2 * second), None);
        assert_eq!(behind(&answer[..47], sent, sent + 2 * second), None);
        answer[1] = 0;
        assert_eq!(behind(&answer, sent, sent + 2 * second), None);
        assert_eq!(behind(&[], sent, sent), None);
    }
}
