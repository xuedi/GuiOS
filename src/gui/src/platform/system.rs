//! Facts about the machine, and turning it off.

use std::{fs, io, thread};

use rustix::system::{RebootCommand, reboot, sysinfo, uname};

use crate::resources::Memory;

pub fn memory() -> Memory {
    let info = sysinfo();
    let unit = u64::from(info.mem_unit);
    let total = info.totalram * unit;
    Memory { used: total - info.freeram * unit, total }
}

pub fn linux_version() -> String {
    uname().release().to_string_lossy().into_owned()
}

pub fn power_off() -> io::Result<()> {
    Ok(reboot(RebootCommand::PowerOff)?)
}

/// Compares how long the machine is running with how long its CPUs were idle.
pub struct CpuMeter {
    last: Uptime,
    cpus: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Uptime {
    total: f64,
    /// Of all CPUs together.
    idle: f64,
}

impl CpuMeter {
    pub fn new() -> io::Result<Self> {
        let cpus = thread::available_parallelism()?.get() as f64;
        Ok(Self { last: Uptime::read()?, cpus })
    }

    /// From 0.0 to 1.0, since the last call.
    pub fn usage(&mut self) -> io::Result<f32> {
        let now = Uptime::read()?;
        let usage = now.usage_since(self.last, self.cpus);
        self.last = now;
        Ok(usage)
    }
}

impl Uptime {
    fn read() -> io::Result<Self> {
        let text = fs::read_to_string("/proc/uptime")?;
        Self::parse(&text).ok_or_else(|| io::Error::other("cannot understand /proc/uptime"))
    }

    /// Two numbers in seconds, such as "12.34 10.05".
    fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.split_whitespace().map(|number| number.parse().ok());
        Some(Self { total: numbers.next()??, idle: numbers.next()?? })
    }

    fn usage_since(self, earlier: Self, cpus: f64) -> f32 {
        let total = (self.total - earlier.total) * cpus;
        if total <= 0.0 {
            return 0.0;
        }
        (1.0 - (self.idle - earlier.idle) / total).clamp(0.0, 1.0) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_usage_is_the_time_not_spent_idle() {
        let before = Uptime::parse("10.00 8.00\n").unwrap();
        let after = Uptime::parse("12.00 9.50\n").unwrap();
        assert_eq!(after.usage_since(before, 1.0), 0.25);
        assert_eq!(after.usage_since(before, 2.0), 0.625);
        assert_eq!(after.usage_since(after, 1.0), 0.0);
        assert_eq!(Uptime::parse("10.00"), None);
    }
}
