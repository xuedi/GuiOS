//! Sets the clock of the machine by asking a time server.

use std::net::IpAddr;
use std::time::Duration;

use super::Task;
use crate::activity::Topic;
use crate::icons;

pub const TASK: Task = Task {
    topic: Topic::System,
    icon: icons::CLOCK,
    first: Duration::from_secs(2),
    every: Duration::from_secs(60 * 60),
    start: |machine, done| {
        machine.set_clock(Box::new(move |result| {
            done(match result {
                Ok(time) => Ok(("NTP update".into(), describe(time.server, time.behind))),
                Err(error) => Err(("NTP failed".into(), format!("NTP: {error}"))),
            })
        }));
    },
};

/// The difference is what had to be added to the clock of GuiOS.
fn describe(server: IpAddr, seconds: f64) -> String {
    let delta = match seconds.abs() {
        0.0..1.0 => format!("{:+.1} ms", seconds * 1000.0),
        1.0..3600.0 => format!("{seconds:+.1} s"),
        _ => format!("{:+.1} hours", seconds / 3600.0),
    };
    format!("NTP: got the latest time from {server}, delta is {delta}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn differences_are_easy_to_read() {
        let is = |seconds, delta: &str| {
            let text = describe([192, 0, 2, 1].into(), seconds);
            assert_eq!(text, format!("NTP: got the latest time from 192.0.2.1, delta is {delta}"));
        };
        is(-0.0004, "-0.4 ms");
        is(0.25, "+250.0 ms");
        is(12.34, "+12.3 s");
        is(-7200.0, "-2.0 hours");
    }
}
