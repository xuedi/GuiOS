//! Reads back what the graphics card painted.

use std::io;

use super::painter::Painter;

/// Rows in a buffer have to begin at a multiple of this.
const ROW: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;

/// A painted frame that is on its way from the graphics card. Getting it takes a while, so
/// that can happen in another thread.
pub struct Capture {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    width: u32,
    row: u32,
    /// Red comes before blue.
    red_first: bool,
}

/// Paint the last frame once more, but where it can be read. Does not wait.
pub fn start(
    painter: &mut Painter,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
) -> io::Result<Capture> {
    let red_first = match format {
        wgpu::TextureFormat::Rgba8Unorm => true,
        wgpu::TextureFormat::Bgra8Unorm => false,
        _ => return Err(io::Error::other(format!("cannot read colors as {format:?}"))),
    };
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let target = painter.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    painter.paint(&target);

    let row = (width * 4).next_multiple_of(ROW);
    let buffer = painter.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = painter.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        size,
    );
    painter.queue.submit([encoder.finish()]);
    Ok(Capture { device: painter.device.clone(), buffer, width, row, red_first })
}

impl Capture {
    /// The pixels as 0xRRGGBB, row by row. Waits for the graphics card.
    pub fn read(self) -> io::Result<Vec<u32>> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.buffer.map_async(wgpu::MapMode::Read, .., move |result| {
            // Nobody is waiting any more if this fails.
            let _ = sender.send(result);
        });
        self.device.poll(wgpu::PollType::wait_indefinitely()).map_err(io::Error::other)?;
        receiver.recv().map_err(io::Error::other)?.map_err(io::Error::other)?;
        let bytes = self.buffer.get_mapped_range(..).map_err(io::Error::other)?;
        let rows = bytes.chunks_exact(self.row as usize);
        let pixels = rows.flat_map(|row| row[..self.width as usize * 4].as_chunks::<4>().0);
        let color = |&[a, b, c, _]: &[u8; 4]| match self.red_first {
            true => u32::from_be_bytes([0, a, b, c]),
            false => u32::from_be_bytes([0, c, b, a]),
        };
        Ok(pixels.map(color).collect())
    }
}
