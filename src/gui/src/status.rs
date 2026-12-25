//! Puts together the text of the bottom bar.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::frame_stats::FrameStats;
use crate::platform::Platform;

pub struct Status {
    /// Live numbers.
    pub left: String,
    /// The time of day.
    pub middle: String,
    /// Facts that stay the same.
    pub right: String,
}

impl Status {
    pub fn new(platform: &Platform, stats: &FrameStats) -> Self {
        let memory = platform.memory();
        let (width, height) = platform.size();
        Self {
            left: format!(
                "{} FPS | {:.1} ms | {}MB",
                stats.fps(),
                // Of the slowest frame.
                stats.slowest().as_secs_f64() * 1000.0,
                memory.used >> 20,
            ),
            middle: time_of_day(),
            right: format!("GuiOS | Linux {} | {width}x{height}", platform.linux_version(),),
        }
    }
}

/// In UTC, like the times of files.
pub fn time_of_day() -> String {
    clock(SystemTime::now())
}

fn clock(now: SystemTime) -> String {
    let seconds = now.duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
    format!("{:02}:{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_clock_has_24_hours() {
        let at = |seconds| clock(UNIX_EPOCH + Duration::from_secs(seconds));
        assert_eq!(at(0), "00:00:00");
        assert_eq!(at(86_400 * 20_000 + 23 * 3600 + 5 * 60 + 9), "23:05:09");
    }
}
