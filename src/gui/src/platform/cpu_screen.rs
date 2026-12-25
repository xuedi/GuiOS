//! Shows pixels drawn by the CPU on a monitor, through the kernel's DRM/KMS interface.

use std::io;

use drm::buffer::{Buffer, DrmFourcc};
use drm::control::{
    AtomicCommitFlags, Device as _, Event, PlaneType, atomic::AtomicModeReq, crtc,
    dumbbuffer::DumbBuffer, framebuffer, plane, property,
};
use drm::{ClientCapability, Device as _};

use super::card::{Card, Output, find_card};
use crate::canvas::{Area, Canvas, join};

struct Frame {
    buffer: DumbBuffer,
    handle: framebuffer::Handle,
}

/// The hardware layer that shows the frames, and its settings that swap them.
struct Plane {
    handle: plane::Handle,
    frame: property::Handle,
    /// Tells the driver which areas are new. Not every driver has it.
    changes: Option<property::Handle>,
}

/// An area as the kernel wants it: `struct drm_mode_rect`.
#[repr(C)]
struct Clip {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

/// Two frames take turns: one is visible while the next is written, so a
/// half-drawn picture is never shown.
///
/// The display goes blank when this is dropped, because that closes the card.
pub struct CpuScreen {
    card: Card,
    output: Output,
    plane: Plane,
    frames: [Frame; 2],
    /// Index of the frame that is not visible.
    hidden: usize,
    /// What the visible frame has and the hidden one still lacks.
    missing: Vec<Area>,
}

impl CpuScreen {
    pub fn open() -> io::Result<Self> {
        let (card, output) = find_card()?;
        let frames = [create_frame(&card, &output)?, create_frame(&card, &output)?];
        let Output { connector, crtc, mode } = output;
        card.set_crtc(crtc, Some(frames[0].handle), (0, 0), &[connector], Some(mode))?;
        let plane = find_plane(&card, crtc)?;
        Ok(Self { card, output, plane, frames, hidden: 1, missing: Vec::new() })
    }

    pub fn size(&self) -> (i32, i32) {
        let (width, height) = self.output.mode.size();
        (width.into(), height.into())
    }

    /// Bring the hidden frame up to date, then swap it with the visible one.
    pub fn show(&mut self, canvas: &mut Canvas) -> io::Result<()> {
        let changed = &canvas.render();
        if changed.is_empty() {
            return Ok(());
        }
        let frame = &mut self.frames[self.hidden];
        let pitch = frame.buffer.pitch() as usize;
        let mut target = self.card.map_dumb_buffer(&mut frame.buffer)?;
        copy(canvas, &join(&self.missing, changed), &mut target, pitch);
        drop(target);

        self.swap(changed)?;
        self.missing = changed.to_vec();
        Ok(())
    }

    fn swap(&mut self, changed: &[Area]) -> io::Result<()> {
        let handle = self.frames[self.hidden].handle;
        let mut request = AtomicModeReq::new();
        request.add_property(
            self.plane.handle,
            self.plane.frame,
            property::Value::Framebuffer(Some(handle)),
        );
        let mut blob = None;
        if let Some(changes) = self.plane.changes {
            let clips: Vec<Clip> = changed
                .iter()
                .map(|area| Clip {
                    left: area.x,
                    top: area.y,
                    right: area.x + area.width,
                    bottom: area.y + area.height,
                })
                .collect();
            let value = self.card.create_property_blob(clips.as_slice())?;
            if let property::Value::Blob(id) = value {
                blob = Some(id);
            }
            request.add_property(self.plane.handle, changes, value);
        }
        let flags = AtomicCommitFlags::PAGE_FLIP_EVENT | AtomicCommitFlags::NONBLOCK;
        self.card.atomic_commit(flags, request)?;
        // Blocks until the swap is done, which also limits GuiOS to the refresh rate.
        while !self.card.receive_events()?.any(|e| matches!(e, Event::PageFlip(_))) {}
        if let Some(id) = blob {
            self.card.destroy_property_blob(id)?;
        }
        self.hidden = 1 - self.hidden;
        Ok(())
    }
}

/// The layer that `set_crtc` puts the first frame on.
fn find_plane(card: &Card, crtc: crtc::Handle) -> io::Result<Plane> {
    card.set_client_capability(ClientCapability::UniversalPlanes, true)?;
    card.set_client_capability(ClientCapability::Atomic, true)?;
    let primary = PlaneType::Primary as u64;
    for handle in card.plane_handles()? {
        if card.get_plane(handle)?.crtc() != Some(crtc) {
            continue;
        }
        let (mut is_primary, mut frame, mut changes) = (false, None, None);
        for (&property, &value) in card.get_properties(handle)?.iter() {
            match card.get_property(property)?.name().to_bytes() {
                b"type" => is_primary = value == primary,
                b"FB_ID" => frame = Some(property),
                b"FB_DAMAGE_CLIPS" => changes = Some(property),
                _ => {}
            }
        }
        if let (true, Some(frame)) = (is_primary, frame) {
            return Ok(Plane { handle, frame, changes });
        }
    }
    Err(io::Error::new(io::ErrorKind::NotFound, "no layer to draw on found"))
}

fn create_frame(card: &Card, output: &Output) -> io::Result<Frame> {
    let (width, height) = output.mode.size();
    let size = (width.into(), height.into());
    let buffer = card.create_dumb_buffer(size, DrmFourcc::Xrgb8888, 32)?;
    let handle = card.add_framebuffer(&buffer, 24, 32)?;
    Ok(Frame { buffer, handle })
}

/// Copy areas of the canvas to a frame, whose rows are `pitch` bytes long.
fn copy(canvas: &Canvas, areas: &[Area], frame: &mut [u8], pitch: usize) {
    for area in areas {
        for y in area.y..area.y + area.height {
            let start = y as usize * pitch + area.x as usize * 4;
            // SAFETY: any u32 is also four valid bytes, and x86 has them in the right order.
            let (_, row, _) = unsafe { canvas.row(area.x, y, area.width).align_to::<u8>() };
            frame[start..start + row.len()].copy_from_slice(row);
        }
    }
}
