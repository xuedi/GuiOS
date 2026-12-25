//! Shows what the graphics card draws on a monitor.

use std::{io, os::fd::AsFd, os::fd::AsRawFd};

use super::card::{Card, Output as Monitor, find_card};
use super::gpu::{Output, capture::Capture, pictures::Shelf};
use crate::canvas::Canvas;

pub struct GpuScreen {
    output: Output,
    size: (i32, i32),
    /// Closing it would blank the screen.
    _card: Card,
}

impl GpuScreen {
    pub fn open() -> io::Result<Self> {
        let (card, Monitor { connector, mode, .. }) = find_card()?;
        let (width, height) = mode.size();
        let pixels = f64::from(mode.hsync().2) * f64::from(mode.vsync().2);
        let target = wgpu::SurfaceTargetUnsafe::Drm {
            fd: card.as_fd().as_raw_fd(),
            plane: 0,
            connector_id: connector.into(),
            width: width.into(),
            height: height.into(),
            // The clock is in kHz, this has to be in thousandths of Hz.
            refresh_rate: (f64::from(mode.clock()) * 1e6 / pixels).round() as u32,
        };
        let size = (width.into(), height.into());
        // SAFETY: the card stays open for as long as the output exists.
        let output = unsafe { Output::open(target, size)? };
        Ok(Self { output, size, _card: card })
    }

    pub fn size(&self) -> (i32, i32) {
        self.size
    }

    pub fn usage(&mut self) -> Option<f32> {
        self.output.usage()
    }

    pub fn shelf(&self) -> Shelf {
        self.output.shelf()
    }

    pub fn capture(&mut self) -> io::Result<Capture> {
        self.output.capture()
    }

    pub fn show(&mut self, canvas: &mut Canvas) -> io::Result<()> {
        self.output.show(canvas)
    }
}
