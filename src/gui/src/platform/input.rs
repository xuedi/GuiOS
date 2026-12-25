//! Reads mouse and keyboard through the kernel's evdev interface (/dev/input/event*).

use std::io;

use evdev::{AbsoluteAxisCode, Device, EventSummary, KeyCode, RelativeAxisCode};
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::keyboard::Keyboard;
use crate::canvas::Point;
use crate::event::{Event, PointerEvent};

struct Source {
    device: Device,
    /// Highest raw X and Y of a tablet or touchscreen; unused by other devices.
    max: Point,
}

pub struct Input {
    sources: Vec<Source>,
    keyboard: Keyboard,
    pointer: Point,
    /// Bottom right pixel of the screen.
    limit: Point,
}

impl Input {
    pub fn open(width: i32, height: i32) -> io::Result<Self> {
        let mut sources = Vec::new();
        for (_, device) in evdev::enumerate() {
            let mut max = Point { x: 1, y: 1 };
            for (axis, info) in device.get_absinfo()? {
                match axis {
                    AbsoluteAxisCode::ABS_X => max.x = info.maximum().max(1),
                    AbsoluteAxisCode::ABS_Y => max.y = info.maximum().max(1),
                    _ => {}
                }
            }
            sources.push(Source { device, max });
        }
        if sources.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, "no mouse or keyboard found"));
        }
        Ok(Self {
            sources,
            keyboard: Keyboard::default(),
            pointer: Point { x: width / 2, y: height / 2 },
            limit: Point { x: width - 1, y: height - 1 },
        })
    }

    /// All input since the last call. Does not wait for any.
    pub fn events(&mut self) -> io::Result<Vec<Event>> {
        let mut fds: Vec<_> =
            self.sources.iter().map(|s| PollFd::new(&s.device, PollFlags::IN)).collect();
        poll(&mut fds, Some(&Timespec { tv_sec: 0, tv_nsec: 0 }))?;
        let ready: Vec<bool> = fds.iter().map(|fd| !fd.revents().is_empty()).collect();

        let mut events = Vec::new();
        for (source, _) in self.sources.iter_mut().zip(ready).filter(|(_, ready)| *ready) {
            for raw in source.device.fetch_events()? {
                let old = self.pointer;
                match raw.destructure() {
                    EventSummary::Key(_, KeyCode::BTN_LEFT, value) => {
                        events.push(Event::Pointer(match value {
                            0 => PointerEvent::Released(self.pointer),
                            _ => PointerEvent::Pressed(self.pointer),
                        }));
                    }
                    // One is enough while the key is held.
                    EventSummary::Key(_, KeyCode::KEY_SYSRQ, 2) => {}
                    EventSummary::Key(_, code, value) => {
                        events.extend(self.keyboard.translate(code, value != 0).map(Event::Key));
                    }
                    EventSummary::RelativeAxis(_, RelativeAxisCode::REL_WHEEL, steps) => {
                        events.push(Event::Scroll(steps));
                    }
                    EventSummary::RelativeAxis(_, RelativeAxisCode::REL_X, by) => {
                        self.pointer.x = (old.x + by).clamp(0, self.limit.x);
                    }
                    EventSummary::RelativeAxis(_, RelativeAxisCode::REL_Y, by) => {
                        self.pointer.y = (old.y + by).clamp(0, self.limit.y);
                    }
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_X, raw) => {
                        self.pointer.x = scale(raw, source.max.x, self.limit.x);
                    }
                    EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_Y, raw) => {
                        self.pointer.y = scale(raw, source.max.y, self.limit.y);
                    }
                    _ => {}
                }
                if self.pointer != old {
                    events.push(Event::Pointer(PointerEvent::Moved(self.pointer)));
                }
            }
        }
        Ok(events)
    }
}

/// Map a raw tablet position in 0..=max to a pixel in 0..=limit.
fn scale(raw: i32, max: i32, limit: i32) -> i32 {
    (i64::from(raw) * i64::from(limit) / i64::from(max)).clamp(0, limit.into()) as i32
}
