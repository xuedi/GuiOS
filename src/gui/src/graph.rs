//! A small graph of the last seconds. New bars slide in on the left and move right.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use crate::canvas::{Area, Canvas, Color};

const BACKGROUND: Color = 0x1a1f29;
const BAR: Color = 0x3d8bfd;
const BORDER: Color = 0x3a4358;

/// Time covered by one bar.
const INTERVAL: Duration = Duration::from_millis(250);
const BAR_WIDTH: i32 = 4;
/// From one bar to the next.
const STEP: i32 = BAR_WIDTH + 1;
/// The width of the sidebar, about 12 seconds.
const MAX_BARS: usize = 48;
/// A number that changes four times a second is hard to read, so it is an average.
const RECENT: usize = 4;

pub struct Graph {
    /// Newest first. Empty while there is nothing to measure.
    bars: VecDeque<f32>,
    updated: Instant,
}

impl Graph {
    pub fn new(now: Instant) -> Self {
        Self { bars: VecDeque::new(), updated: now }
    }

    /// Whether it is time to `add` the next measurement.
    pub fn is_due(&self, now: Instant) -> bool {
        now - self.updated >= INTERVAL
    }

    pub fn add(&mut self, now: Instant, value: Option<f32>) {
        match value {
            Some(value) => self.bars.push_front(value),
            None => self.bars.clear(),
        }
        self.bars.truncate(MAX_BARS);
        self.updated = now;
    }

    /// The average of the last second.
    pub fn recent(&self) -> Option<f32> {
        let count = self.bars.len().min(RECENT);
        (count > 0).then(|| self.bars.iter().take(count).sum::<f32>() / count as f32)
    }

    pub fn highest(&self) -> f32 {
        self.bars.iter().copied().fold(0.0, f32::max)
    }

    /// A bar with the value `full` is as high as the area.
    pub fn draw(&self, canvas: &mut Canvas, area: Area, full: f32, now: Instant) {
        canvas.fill(area, BACKGROUND);
        let inside =
            Area { x: area.x + 1, y: area.y + 1, width: area.width - 2, height: area.height - 2 };
        for bar in self.layout(inside, full, now) {
            canvas.fill(bar, BAR);
        }
        canvas.outline(area, BORDER);
    }

    /// The visible part of every bar.
    fn layout(&self, area: Area, full: f32, now: Instant) -> Vec<Area> {
        let progress = (now - self.updated).as_secs_f32() / INTERVAL.as_secs_f32();
        // A new bar starts just outside the left edge and is fully visible when the next one comes.
        let first = area.x - STEP + (progress.min(1.0) * STEP as f32) as i32;
        let bars = self.bars.iter().zip((first..area.x + area.width).step_by(STEP as usize));
        bars.map(|(value, x)| {
            let left = x.max(area.x);
            let right = (x + BAR_WIDTH).min(area.x + area.width);
            // At least one pixel, so there is movement even if nothing happens.
            let height =
                (((value / full).clamp(0.0, 1.0) * area.height as f32).round() as i32).max(1);
            Area { x: left, y: area.y + area.height - height, width: right - left, height }
        })
        .filter(|bar| bar.width > 0)
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area { x: 100, y: 10, width: 12, height: 40 };

    #[test]
    fn bars_enter_on_the_left_and_move_right() {
        let start = Instant::now();
        let mut graph = Graph::new(start);
        assert!(!graph.is_due(start + INTERVAL / 2));
        assert!(graph.is_due(start + INTERVAL));

        graph.add(start, Some(1.0));
        assert_eq!(graph.layout(AREA, 2.0, start), []);
        let half = Area { x: 100, y: 30, width: 4, height: 20 };
        assert_eq!(graph.layout(AREA, 2.0, start + INTERVAL), [half]);

        graph.add(start + INTERVAL, Some(2.0));
        let full = Area { x: 100, y: 10, width: 4, height: 40 };
        let moved = Area { x: 105, ..half };
        assert_eq!(graph.layout(AREA, 2.0, start + 2 * INTERVAL), [full, moved]);
    }

    #[test]
    fn bars_are_cut_off_at_the_edges() {
        let start = Instant::now();
        let mut graph = Graph::new(start);
        for _ in 0..10 {
            graph.add(start, Some(0.0));
        }
        for ms in 0..=250 {
            for bar in graph.layout(AREA, 2.0, start + Duration::from_millis(ms)) {
                assert!(bar.x >= AREA.x && bar.x + bar.width <= AREA.x + AREA.width);
                assert_eq!(bar.height, 1);
            }
        }
    }

    #[test]
    fn the_value_is_an_average_until_there_is_nothing_to_measure() {
        let now = Instant::now();
        let mut graph = Graph::new(now);
        assert_eq!(graph.recent(), None);
        for value in [9.0, 1.0, 2.0, 3.0, 4.0] {
            graph.add(now, Some(value));
        }
        assert_eq!((graph.recent(), graph.highest()), (Some(2.5), 9.0));
        graph.add(now, None);
        assert_eq!((graph.recent(), graph.highest()), (None, 0.0));
    }
}
