//! Measures how long the graphics card works on the frames of GuiOS.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::time::Instant;

/// The two times, before and after a frame, as 64-bit numbers.
const SIZE: u64 = 16;

const IDLE: u8 = 0;
/// The graphics card has not finished the measured frame yet.
const WAITING: u8 = 1;
const READY: u8 = 2;
const FAILED: u8 = 3;

pub struct Timer {
    queries: wgpu::QuerySet,
    /// Only a buffer like this can take the times, and only the other one can be read.
    times: wgpu::Buffer,
    readable: wgpu::Buffer,
    state: Arc<AtomicU8>,
    /// Seconds per step of the clock of the graphics card.
    step: f64,
    /// How long the last measured frame took. The result comes a few frames later, and in
    /// between this counts for the others too.
    frame: f64,
    /// Seconds of work since `since`.
    busy: f64,
    since: Instant,
}

impl Timer {
    /// What a graphics card needs for it.
    pub const FEATURE: wgpu::Features = wgpu::Features::TIMESTAMP_QUERY;

    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(Self::FEATURE) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: SIZE,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            times: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            readable: buffer(wgpu::BufferUsages::MAP_READ),
            state: Arc::new(AtomicU8::new(IDLE)),
            step: f64::from(queue.get_timestamp_period()) / 1e9,
            frame: 0.0,
            busy: 0.0,
            since: Instant::now(),
        })
    }

    /// Call before each frame. Never waits. Returns what the frame needs to be measured,
    /// unless the result of an earlier one is still on its way.
    pub fn begin(&mut self, device: &wgpu::Device) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        // A lost graphics card is noticed when drawing.
        let _ = device.poll(wgpu::PollType::Poll);
        if self.state.load(SeqCst) == READY {
            if let Ok(bytes) = self.readable.get_mapped_range(..) {
                let time = |at| u64::from_le_bytes(std::array::from_fn(|n| bytes[at + n]));
                self.frame = time(8).saturating_sub(time(0)) as f64 * self.step;
            }
            self.readable.unmap();
            self.state.store(IDLE, SeqCst);
        }
        self.busy += self.frame;
        (self.state.load(SeqCst) == IDLE).then_some(wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        })
    }

    /// Call at the end of each frame.
    pub fn end(&self, encoder: &mut wgpu::CommandEncoder) {
        if self.state.load(SeqCst) != IDLE {
            return;
        }
        encoder.resolve_query_set(&self.queries, 0..2, &self.times, 0);
        encoder.copy_buffer_to_buffer(&self.times, 0, &self.readable, 0, SIZE);
        self.state.store(WAITING, SeqCst);
        let state = self.state.clone();
        encoder.map_buffer_on_submit(&self.readable, wgpu::MapMode::Read, .., move |result| {
            state.store(if result.is_ok() { READY } else { FAILED }, SeqCst);
        });
    }

    /// The part of the time since the last call that was spent working, from 0.0 to 1.0.
    pub fn usage(&mut self) -> f32 {
        let now = Instant::now();
        let passed = (now - self.since).as_secs_f64();
        let usage = if passed > 0.0 { self.busy / passed } else { 0.0 };
        (self.busy, self.since) = (0.0, now);
        usage.clamp(0.0, 1.0) as f32
    }
}
