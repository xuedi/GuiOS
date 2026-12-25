//! Looks up what Linux knows about the machine.

use std::os::unix::fs::MetadataExt;
use std::{fs, io};

use rustix::fs::statvfs;

use super::{clock, disk::FOLDER, messages::Messages, network, ping};
use crate::machine::{ClockSet, Machine, Message, Network, Process, Report, Space};

/// Linux counts CPU time in hundredths of a second, and memory in pages.
const TICKS: u64 = 100;
const PAGE: u64 = 4096;

pub struct LinuxMachine;

impl Machine for LinuxMachine {
    fn space(&self) -> io::Result<Option<Space>> {
        // Without a disk, the folder is just a part of the memory.
        if fs::metadata(FOLDER)?.dev() == fs::metadata("/")?.dev() {
            return Ok(None);
        }
        let info = statvfs(FOLDER)?;
        let used = (info.f_blocks - info.f_bfree) * info.f_frsize;
        Ok(Some(Space { used, free: info.f_bavail * info.f_frsize }))
    }

    fn messages(&self) -> io::Result<Vec<Message>> {
        Messages::open()?.read()
    }

    fn processes(&self) -> io::Result<Vec<Process>> {
        let mut processes: Vec<Process> = fs::read_dir("/proc")?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                path.file_name()?.to_str()?.parse::<u32>().ok()?;
                parse_process(&fs::read_to_string(path.join("stat")).ok()?)
            })
            .collect();
        processes.sort_by_key(|process| process.id);
        Ok(processes)
    }

    fn network(&self) -> io::Result<Option<Network>> {
        network::connection()
    }

    fn ping(&self, host: &str, report: Report) {
        ping::start(host, report);
    }

    fn set_clock(&self, done: ClockSet) {
        clock::start(done);
    }
}

/// Such as "1 (gui) S 0 ...". The name can contain anything, even a bracket.
fn parse_process(stat: &str) -> Option<Process> {
    let (head, tail) = stat.rsplit_once(')')?;
    let (id, name) = head.split_once(" (")?;
    let id = id.parse().ok()?;
    let fields: Vec<&str> = tail.split_whitespace().collect();
    let number = |n: usize| fields.get(n)?.parse::<u64>().ok();
    Some(Process {
        id,
        name: name.into(),
        // Number 2 starts all parts of the kernel.
        kernel: id == 2 || number(1)? == 2,
        time: (number(11)? + number(12)?) / TICKS,
        memory: number(21)? * PAGE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn understands_processes() {
        let stat = "7 (a) (b) S 2 0 0 0 -1 2129984 0 0 0 0 150 60 0 0 20 0 1 0 3 0 5 1844";
        let process = parse_process(stat).unwrap();
        assert_eq!((process.id, process.name.as_str(), process.kernel), (7, "a) (b", true));
        assert_eq!((process.time, process.memory), (2, 5 * 4096));
    }
}
