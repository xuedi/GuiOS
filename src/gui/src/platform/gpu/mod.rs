//! Lets the graphics card run the commands of a canvas, through Vulkan. Needs a graphics
//! driver (Mesa), which the image contains.

pub mod capture;
mod painter;
pub mod pictures;
mod pipelines;
mod resources;
#[cfg(test)]
mod tests;
mod timer;

use std::io;

use crate::canvas::Canvas;
use capture::Capture;
use painter::Painter;
use pictures::Shelf;

/// Shows a canvas on a monitor.
pub struct Output {
    surface: wgpu::Surface<'static>,
    configuration: wgpu::SurfaceConfiguration,
    painter: Painter,
}

impl Output {
    /// # Safety
    /// Whatever the target refers to must exist for as long as the output does.
    pub unsafe fn open(
        target: wgpu::SurfaceTargetUnsafe,
        (width, height): (i32, i32),
    ) -> io::Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        // SAFETY: see above.
        let surface =
            unsafe { instance.create_surface_unsafe(target) }.map_err(io::Error::other)?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .map_err(io::Error::other)?;
        println!("gui: drawing with {}", adapter.get_info().name);

        let mut configuration =
            surface
                .get_default_config(&adapter, width as u32, height as u32)
                .ok_or_else(|| io::Error::other("the graphics card cannot draw in this window"))?;
        let modes = surface.get_capabilities(&adapter).present_modes;
        // Never wait for the monitor here, the main loop already has a steady rhythm.
        if modes.contains(&wgpu::PresentMode::Mailbox) {
            configuration.present_mode = wgpu::PresentMode::Mailbox;
        }
        // Mix colors the same way as the canvas does.
        configuration.format = configuration.format.remove_srgb_suffix();
        let painter = Painter::new(&adapter, configuration.format)?;
        surface.configure(&painter.device, &configuration);
        Ok(Self { surface, configuration, painter })
    }

    /// How busy the graphics card was with the frames of GuiOS since the last call.
    pub fn usage(&mut self) -> Option<f32> {
        self.painter.timer.as_mut().map(|timer| timer.usage())
    }

    /// Where to put pictures for `Canvas::picture`.
    pub fn shelf(&self) -> Shelf {
        self.painter.pictures.shelf.clone()
    }

    /// The frame that was shown last.
    pub fn capture(&mut self) -> io::Result<Capture> {
        let size = (self.configuration.width, self.configuration.height);
        capture::start(&mut self.painter, size, self.configuration.format)
    }

    pub fn show(&mut self, canvas: &mut Canvas) -> io::Result<()> {
        if !self.painter.prepare(&canvas.take_commands()) {
            return Ok(());
        }
        use wgpu::CurrentSurfaceTexture::{Outdated, Suboptimal, Success};
        let mut frame = self.surface.get_current_texture();
        if let Outdated = frame {
            self.surface.configure(&self.painter.device, &self.configuration);
            frame = self.surface.get_current_texture();
        }
        let (Success(frame) | Suboptimal(frame)) = frame else {
            // For example while the window is hidden. Try again with the next frame.
            self.painter.forget();
            return Ok(());
        };
        self.painter.paint(&frame.texture);
        self.painter.queue.present(frame);
        Ok(())
    }
}
