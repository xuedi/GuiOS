//! How many frames were drawn in the last second, and how long the slowest took.

use std::time::{Duration, Instant};

const SECOND: Duration = Duration::from_secs(1);

pub struct FrameStats {
    /// When the current second of counting began.
    since: Instant,
    frames: u32,
    current_slowest: Duration,
    /// Results of the last finished second.
    fps: u32,
    slowest: Duration,
}

impl FrameStats {
    pub fn new(now: Instant) -> Self {
        Self {
            since: now,
            frames: 0,
            current_slowest: Duration::ZERO,
            fps: 0,
            slowest: Duration::ZERO,
        }
    }

    pub fn fps(&self) -> u32 {
        self.fps
    }

    pub fn slowest(&self) -> Duration {
        self.slowest
    }

    pub fn frame_drawn(&mut self, now: Instant, took: Duration) {
        self.frames += 1;
        self.current_slowest = self.current_slowest.max(took);
        let elapsed = now - self.since;
        if elapsed >= SECOND {
            self.fps = (f64::from(self.frames) / elapsed.as_secs_f64()).round() as u32;
            self.slowest = std::mem::take(&mut self.current_slowest);
            self.frames = 0;
            self.since = now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_change_once_a_second() {
        let start = Instant::now();
        let mut stats = FrameStats::new(start);
        for n in 1..30 {
            stats.frame_drawn(start + n * SECOND / 30, Duration::from_millis(n.into()));
        }
        assert_eq!(stats.fps(), 0);
        stats.frame_drawn(start + SECOND, Duration::ZERO);
        assert_eq!(stats.fps(), 30);
        assert_eq!(stats.slowest(), Duration::from_millis(29));

        stats.frame_drawn(start + 2 * SECOND, Duration::from_millis(5));
        assert_eq!(stats.fps(), 1);
        assert_eq!(stats.slowest(), Duration::from_millis(5));
    }
}
