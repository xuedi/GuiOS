//! Reads the messages of the Linux kernel, as they are.

use std::fs::File;
use std::io::{self, ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;

use rustix::fs::OFlags;

use crate::machine::Message;

/// Begins with the oldest one that Linux still has.
pub struct Messages(File);

impl Messages {
    pub fn open() -> io::Result<Self> {
        let flags = OFlags::NONBLOCK.bits() as i32;
        Ok(Self(File::options().read(true).custom_flags(flags).open("/dev/kmsg")?))
    }

    /// All since the last call. Never waits for more.
    pub fn read(&mut self) -> io::Result<Vec<Message>> {
        let mut messages = Vec::new();
        let mut buffer = [0; 8192];
        loop {
            // Each read returns one message.
            match self.0.read(&mut buffer) {
                Ok(0) => return Ok(messages),
                Ok(length) => {
                    messages.extend(parse(&String::from_utf8_lossy(&buffer[..length])));
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => return Ok(messages),
                // The oldest ones were just replaced by new ones; carry on after them.
                Err(error) if error.kind() == ErrorKind::BrokenPipe => {}
                Err(error) => return Err(error),
            }
        }
    }
}

/// Such as "6,339,5140900,-;NET: Registered". Lines after the first are details.
fn parse(record: &str) -> Option<Message> {
    let (head, text) = record.split_once(';')?;
    let mut numbers = head.split(',').map(|number| number.parse::<u64>().ok());
    let level = (numbers.next()?? & 7) as u8;
    let microseconds = numbers.nth(1)??;
    let text = text.lines().next()?.into();
    Some(Message { time: microseconds as f64 / 1e6, level, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_messages() {
        let message = parse("28,339,5140900,-;ext4: mounted; fine\n SUBSYSTEM=x\n").unwrap();
        assert_eq!((message.level, message.time), (4, 5.1409));
        assert_eq!(message.text, "ext4: mounted; fine");
        assert!(parse("nonsense").is_none());
    }
}
