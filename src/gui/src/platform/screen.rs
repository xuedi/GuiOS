//! The monitor. The graphics card does the drawing, or the CPU if there is no driver
//! for the card.

use std::io;

use super::screenshot::Pixels;
use super::{cpu_screen::CpuScreen, gpu::pictures::Shelf, gpu_screen::GpuScreen};
use crate::canvas::Canvas;

pub enum Screen {
    Gpu(Box<GpuScreen>),
    Cpu(CpuScreen),
}

impl Screen {
    pub fn open() -> io::Result<Self> {
        match GpuScreen::open() {
            Ok(screen) => Ok(Self::Gpu(Box::new(screen))),
            Err(error) => {
                println!("gui: drawing with the CPU, because: {error}");
                Ok(Self::Cpu(CpuScreen::open()?))
            }
        }
    }

    pub fn size(&self) -> (i32, i32) {
        match self {
            Self::Gpu(screen) => screen.size(),
            Self::Cpu(screen) => screen.size(),
        }
    }

    /// Nothing if the graphics card is not used, or cannot measure it.
    pub fn gpu_usage(&mut self) -> Option<f32> {
        match self {
            Self::Gpu(screen) => screen.usage(),
            Self::Cpu(_) => None,
        }
    }

    /// Where other programs put their pictures. The CPU cannot show those.
    pub fn shelf(&self) -> Option<Shelf> {
        match self {
            Self::Gpu(screen) => Some(screen.shelf()),
            Self::Cpu(_) => None,
        }
    }

    /// The pixels of the frame that was shown last.
    pub fn capture(&mut self, canvas: &Canvas) -> io::Result<Pixels> {
        match self {
            Self::Gpu(screen) => {
                let capture = screen.capture()?;
                Ok(Box::new(|| capture.read()))
            }
            Self::Cpu(_) => {
                let pixels = canvas.pixels().to_vec();
                Ok(Box::new(|| Ok(pixels)))
            }
        }
    }

    pub fn show(&mut self, canvas: &mut Canvas) -> io::Result<()> {
        match self {
            Self::Gpu(screen) => screen.show(canvas),
            Self::Cpu(screen) => screen.show(canvas),
        }
    }
}
