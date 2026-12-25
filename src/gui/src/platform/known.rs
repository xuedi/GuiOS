//! The messages of the Linux kernel that become activities, in simple words. All others
//! are left out; the command `dmesg` shows them. To add one, copy its text from there or
//! from the source of the kernel, and put a real example into the test.

use crate::activity::{Activities, Topic};
use crate::icons::{self, Icon};

struct Known {
    /// Each `*` stands for any text.
    pattern: &'static str,
    icon: Icon,
    short: &'static str,
    /// `{1}` is what the first `*` stands for, and so on.
    long: &'static str,
    problem: bool,
    /// Also if it comes while the machine starts, when it is normal for some.
    at_start: bool,
}

const fn good(pattern: &'static str, icon: Icon, short: &'static str, long: &'static str) -> Known {
    Known { pattern, icon, short, long, problem: false, at_start: true }
}

const fn bad(pattern: &'static str, icon: Icon, short: &'static str, long: &'static str) -> Known {
    Known { pattern, icon, short, long, problem: true, at_start: true }
}

/// The first one that fits counts.
const ALL: &[Known] = &[
    good(
        "EXT4-fs (*): recovery complete",
        icons::DISK,
        "Disk repaired",
        "Disk: {1} was not closed properly the last time, and was put in order",
    ),
    good(
        "EXT4-fs (*): mounted filesystem * r/w with*",
        icons::DISK,
        "Disk connected",
        "Disk: {1} is ready to read and write",
    ),
    good(
        "virtio_blk *: [*] new size: * logical blocks (*/*)",
        icons::DISK,
        "Disk resized",
        "Disk: {2} now has {5}",
    ),
    bad(
        "EXT4-fs (*): mounted filesystem * ro with*",
        icons::DISK,
        "Disk is read-only",
        "Disk: {1} can only be read, nothing can be saved",
    ),
    bad(
        "EXT4-fs (*): Remounting filesystem read-only",
        icons::DISK,
        "Disk is read-only",
        "Disk: after an error {1} can only be read, nothing can be saved",
    ),
    bad(
        "EXT4-fs (*): warning: mounting unchecked fs*",
        icons::DISK,
        "Disk needs a check",
        "Disk: the files on {1} may be damaged, it has to be checked",
    ),
    bad(
        "EXT4-fs error (device *)*",
        icons::DISK,
        "Disk is damaged",
        "Disk: something is wrong with the files on {1}",
    ),
    bad(
        "* error, dev *, sector *",
        icons::DISK,
        "Disk error",
        "Disk: could not read or write a part of {2} ({1} error)",
    ),
    bad(
        "Out of memory: Killed process * (*) total-vm:*",
        icons::MEMORY,
        "Out of memory",
        "Memory: it was full, so Linux ended the program {2} (number {1})",
    ),
    bad(
        "*[*]: segfault at *",
        icons::PROBLEM,
        "Program crashed",
        "Program: {1} (number {2}) crashed, it used memory that is not its own",
    ),
    bad(
        "traps: *[*] * ip:*",
        icons::PROBLEM,
        "Program crashed",
        "Program: {1} (number {2}) crashed ({3})",
    ),
    bad(
        "Oops: *",
        icons::PROBLEM,
        "Linux has a problem",
        "Linux: a part of the kernel crashed ({1}), better start again",
    ),
    bad(
        "*: * temperature is above threshold*",
        icons::CPU,
        "CPU is too hot",
        "CPU: {1} is too hot and works slower until it has cooled down",
    ),
    bad(
        "clocksource: timekeeping watchdog on CPU*: Marking clocksource '*' as unstable*",
        icons::CLOCK,
        "Clock is unsteady",
        "Clock: {2} does not run evenly, Linux uses another one",
    ),
    bad(
        "[drm:* *ERROR* response *",
        icons::GPU,
        "Graphics error",
        "Graphics: the card refused an order",
    ),
    Known {
        at_start: false,
        ..good(
            "input: * as /devices/*",
            icons::PLUG,
            "Device connected",
            "Devices: {1} is ready to use",
        )
    },
];

/// Notes an activity if the message is a known one.
pub fn note(message: &str, at_start: bool, activities: &Activities) {
    let mut fitting = ALL.iter().filter_map(|known| Some((known, parts(known.pattern, message)?)));
    let Some((known, parts)) = fitting.next() else { return };
    if at_start && !known.at_start {
        return;
    }
    let long = (1..).zip(parts).fold(known.long.to_owned(), |long, (number, part)| {
        long.replace(&format!("{{{number}}}"), part)
    });
    let add = if known.problem { Activities::add_problem } else { Activities::add };
    add(activities, Topic::Linux, known.icon, known.short, long);
}

/// What each `*` stands for, or nothing if the message is a different one.
fn parts<'a>(pattern: &str, message: &'a str) -> Option<Vec<&'a str>> {
    let mut pieces = pattern.split('*');
    let mut rest = message.strip_prefix(pieces.next()?)?;
    let mut parts = Vec::new();
    let mut pieces = pieces.peekable();
    while let Some(piece) = pieces.next() {
        // The last piece has to be at the end.
        let at = match pieces.peek() {
            Some(_) => rest.find(piece)?,
            None => rest.strip_suffix(piece)?.len(),
        };
        parts.push(&rest[..at]);
        rest = &rest[at + piece.len()..];
    }
    rest.is_empty().then_some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One message for each known one, in the same order, and what becomes of it.
    const EXAMPLES: &[(&str, &str)] = &[
        (
            "EXT4-fs (vda): recovery complete",
            "Disk: vda was not closed properly the last time, and was put in order",
        ),
        (
            "EXT4-fs (vda): mounted filesystem 01234567-89ab-cdef-0123-456789abcdef r/w with \
             ordered data mode. Quota mode: disabled.",
            "Disk: vda is ready to read and write",
        ),
        (
            "virtio_blk virtio4: [vda] new size: 4194304 512-byte logical blocks \
             (2.15 GB/2.00 GiB)",
            "Disk: vda now has 2.00 GiB",
        ),
        (
            "EXT4-fs (vda): mounted filesystem 01234567-89ab-cdef-0123-456789abcdef ro with \
             ordered data mode. Quota mode: disabled.",
            "Disk: vda can only be read, nothing can be saved",
        ),
        (
            "EXT4-fs (vda): Remounting filesystem read-only",
            "Disk: after an error vda can only be read, nothing can be saved",
        ),
        (
            "EXT4-fs (vda): warning: mounting unchecked fs, running e2fsck is recommended",
            "Disk: the files on vda may be damaged, it has to be checked",
        ),
        (
            "EXT4-fs error (device vda): ext4_lookup:1787: inode #2: comm gui: bad inode",
            "Disk: something is wrong with the files on vda",
        ),
        (
            "I/O error, dev vda, sector 2048 op 0x0:(READ) flags 0x80700 phys_seg 1 prio class 2",
            "Disk: could not read or write a part of vda (I/O error)",
        ),
        (
            "Out of memory: Killed process 71 (browser) total-vm:3012344kB, anon-rss:1200kB, \
             file-rss:0kB, shmem-rss:0kB, UID:1000 pgtables:3000kB oom_score_adj:0",
            "Memory: it was full, so Linux ended the program browser (number 71)",
        ),
        (
            "browser[71]: segfault at 10 ip 00007f5c1 sp 00007ffd error 4 in browser[1000+200]",
            "Program: browser (number 71) crashed, it used memory that is not its own",
        ),
        (
            "traps: browser[71] trap invalid opcode ip:7f5c1 sp:7ffd error:0 in browser[1000]",
            "Program: browser (number 71) crashed (trap invalid opcode)",
        ),
        (
            "Oops: general protection fault, probably for non-canonical address: 0000 [#1] SMP",
            "Linux: a part of the kernel crashed (general protection fault, probably for \
             non-canonical address: 0000 [#1] SMP), better start again",
        ),
        (
            "CPU3: Core temperature is above threshold, cpu clock is throttled (total events = 1)",
            "CPU: CPU3 is too hot and works slower until it has cooled down",
        ),
        (
            "clocksource: timekeeping watchdog on CPU1: Marking clocksource 'tsc' as unstable \
             because the skew is too large:",
            "Clock: tsc does not run evenly, Linux uses another one",
        ),
        (
            "[drm:virtio_gpu_dequeue_ctrl_func] *ERROR* response 0x1200 (command 0x103)",
            "Graphics: the card refused an order",
        ),
        (
            "input: QEMU Virtio Keyboard as /devices/pci0000:00/0000:00:03.0/virtio2/input/input2",
            "Devices: QEMU Virtio Keyboard is ready to use",
        ),
    ];

    fn long(message: &str, at_start: bool) -> Option<String> {
        let activities = Activities::default();
        note(message, at_start, &activities);
        activities.since(0).0.pop().map(|activity| activity.long)
    }

    #[test]
    fn known_messages_get_our_own_words() {
        assert_eq!(EXAMPLES.len(), ALL.len());
        for (known, (message, text)) in ALL.iter().zip(EXAMPLES) {
            assert!(parts(known.pattern, message).is_some(), "{} is {message}", known.pattern);
            assert_eq!(long(message, false).as_deref(), Some(*text));
        }
    }

    #[test]
    fn all_others_are_left_out() {
        for message in [
            "",
            "br-0123456789ab: port 1(veth0123456) entered blocking state",
            "NET: Registered PF_INET protocol family",
            "[drm] Initialized virtio_gpu 0.1.0 for 0000:00:01.0 on minor 0",
            "virtio_blk virtio4: [vda] 2097152 512-byte logical blocks (1.07 GB/1.00 GiB)",
            "00:03: ttyS0 at I/O 0x3f8 (irq = 4, base_baud = 115200) is a 16550A",
        ] {
            assert_eq!(long(message, false), None, "{message}");
        }
        // Every device is connected while the machine starts.
        assert_eq!(long(EXAMPLES[EXAMPLES.len() - 1].0, true), None);
    }
}
