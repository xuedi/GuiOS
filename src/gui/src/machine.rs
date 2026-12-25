//! What the terminal wants to know about the machine. `platform` gets it from Linux.

use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::time::Duration;

/// In bytes.
pub struct Space {
    pub used: u64,
    pub free: u64,
}

/// Something the Linux kernel reported.
pub struct Message {
    /// Seconds since the start.
    pub time: f64,
    /// From 0, the worst, to 7.
    pub level: u8,
    pub text: String,
}

pub struct Process {
    pub id: u32,
    pub name: String,
    /// Part of the kernel, not a program.
    pub kernel: bool,
    /// In bytes.
    pub memory: u64,
    /// Seconds a CPU has worked for it.
    pub time: u64,
}

/// How the machine is connected.
pub struct Network {
    pub card: String,
    pub address: Ipv4Addr,
    /// Everything that is not nearby goes through it.
    pub gateway: Ipv4Addr,
    /// Knows the addresses of names.
    pub name_server: Option<Ipv4Addr>,
}

/// What happens during a ping, in this order.
pub enum Ping {
    /// The address of the name.
    Found(Ipv4Addr),
    Answer(Duration),
    Silence,
    /// The name has no address, or there is nobody to ask.
    Unknown,
    Failed(io::Error),
}

/// Gets the news from something that runs in the background. Returns whether to go on.
pub type Report = Box<dyn Fn(Ping) -> bool + Send>;

/// What a time server answered.
pub struct ServerTime {
    pub server: IpAddr,
    /// Seconds that the clock of GuiOS was behind.
    pub behind: f64,
}

/// Gets the answer once the clock is right.
pub type ClockSet = Box<dyn FnOnce(io::Result<ServerTime>) + Send>;

pub trait Machine {
    /// Of the disk, or nothing if there is none.
    fn space(&self) -> io::Result<Option<Space>>;
    fn messages(&self) -> io::Result<Vec<Message>>;
    fn processes(&self) -> io::Result<Vec<Process>>;
    /// Nothing if there is no connection.
    fn network(&self) -> io::Result<Option<Network>>;
    /// Returns at once and does everything in the background.
    fn ping(&self, host: &str, report: Report);
    /// Asks the internet for the time. Returns at once and does everything in the background.
    fn set_clock(&self, done: ClockSet);
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub struct Example;

    impl Machine for Example {
        fn space(&self) -> io::Result<Option<Space>> {
            Ok(Some(Space { used: 300 << 20, free: 900 << 20 }))
        }

        fn messages(&self) -> io::Result<Vec<Message>> {
            Ok(vec![Message { time: 1.5, level: 6, text: "hello".into() }])
        }

        fn processes(&self) -> io::Result<Vec<Process>> {
            let gui =
                Process { id: 1, name: "gui".into(), kernel: false, memory: 5 << 20, time: 75 };
            let kernel =
                Process { id: 12, name: "kworker/0".into(), kernel: true, memory: 0, time: 0 };
            Ok(vec![gui, kernel])
        }

        fn network(&self) -> io::Result<Option<Network>> {
            let [address, gateway] = [15, 2].map(|last| Ipv4Addr::new(10, 0, 2, last));
            Ok(Some(Network { card: "eth0".into(), address, gateway, name_server: None }))
        }

        fn ping(&self, _: &str, report: Report) {
            report(Ping::Found(Ipv4Addr::new(10, 0, 2, 2)));
            report(Ping::Answer(Duration::from_micros(1500)));
            report(Ping::Silence);
        }

        fn set_clock(&self, done: ClockSet) {
            done(Ok(ServerTime { server: [192, 0, 2, 1].into(), behind: 0.012 }));
        }
    }
}
