//! Looks how full the disk is.

use std::time::Duration;

use super::{MINUTE, Task};
use crate::activity::Topic;
use crate::icons;
use crate::listing::short;

/// From here on there is a warning.
const FULL: u64 = 90;

pub const TASK: Task = Task {
    topic: Topic::System,
    icon: icons::DISK,
    first: Duration::from_secs(4),
    every: Duration::from_secs(30 * MINUTE.as_secs()),
    start: |machine, done| {
        done(match machine.space() {
            Ok(Some(space)) => {
                let percent = space.used * 100 / (space.used + space.free).max(1);
                let long = format!("Disk: {percent}% full, {}B free", short(space.free));
                if percent < FULL {
                    Ok(("Disk check".into(), long))
                } else {
                    Err(("Disk almost full".into(), long))
                }
            }
            Ok(None) => {
                Err(("No disk".into(), "Disk: there is none, so nothing will be remembered".into()))
            }
            Err(error) => Err(("Disk problem".into(), format!("Disk: {error}"))),
        });
    },
};
