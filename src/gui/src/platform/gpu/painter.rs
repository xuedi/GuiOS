//! Turns the commands of a canvas into something for the graphics card, and runs them.

use std::collections::HashMap;
use std::io;
use std::rc::Rc;

use super::pictures::Pictures;
use super::pipelines::create_pipelines;
use super::resources::{bind_texture, create_buffer, create_texture, write};
use super::timer::Timer;
use crate::canvas::{Area, Command, Mesh, Point, Shape, Vertex};
use crate::web::PictureId;

/// Width and height of the texture for letters.
const ATLAS: i32 = 2048;

/// What the shader gets for each command: the bounds, six numbers that depend on the
/// kind, the color and the kind.
pub type Instance = [i32; 12];

/// Turns commands into something for the graphics card, and runs them.
pub struct Painter {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    /// Not every graphics card can measure time.
    pub timer: Option<Timer>,
    pipeline: wgpu::RenderPipeline,
    mesh_pipeline: wgpu::RenderPipeline,
    screen: wgpu::Buffer,
    basics: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    instance_buffer: wgpu::Buffer,
    vertex_buffer: wgpu::Buffer,

    atlas: wgpu::Texture,
    /// Where each letter is in the atlas, by its hash.
    places: HashMap<u64, Point>,
    /// The next free place, and the height of the row it is in.
    free: Point,
    row_height: i32,

    /// The texture of the meshes, and its version. Empty until there is a mesh.
    texture: (u64, wgpu::BindGroup),
    /// Those that other programs draw.
    pub pictures: Pictures,

    frame: Frame,
}

/// Everything about a frame. Equal frames look the same.
#[derive(Default)]
struct Frame {
    instances: Vec<Instance>,
    /// Before which instance each mesh is drawn, and the area it may touch.
    meshes: Vec<(u32, Area, Rc<Mesh>)>,
    /// Which instances are pictures; everything about them is there, too.
    pictures: Vec<(u32, PictureId)>,
}

impl PartialEq for Frame {
    fn eq(&self, other: &Self) -> bool {
        self.instances == other.instances
            && self.meshes.len() == other.meshes.len()
            && self
                .meshes
                .iter()
                .zip(&other.meshes)
                .all(|(a, b)| (a.0, a.1, a.2.hash) == (b.0, b.1, b.2.hash))
    }
}

// SAFETY: just numbers, without any gaps between them.
unsafe impl bytemuck::Zeroable for Vertex {}
unsafe impl bytemuck::Pod for Vertex {}

impl Painter {
    pub fn new(adapter: &wgpu::Adapter, format: wgpu::TextureFormat) -> io::Result<Self> {
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            required_features: adapter.features() & Timer::FEATURE,
            ..Default::default()
        }))
        .map_err(io::Error::other)?;
        let timer = Timer::new(&device, &queue);

        let texture_entry = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let screen_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let basics_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[screen_entry, texture_entry(1)],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[texture_entry(0)],
        });

        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let atlas = create_texture(&device, ATLAS, ATLAS);
        let basics = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &basics_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &atlas.create_view(&Default::default()),
                    ),
                },
            ],
        });

        let shader = device.create_shader_module(wgpu::include_wgsl!("painter.wgsl"));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&basics_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let (pipeline, mesh_pipeline) = create_pipelines(&device, &layout, &shader, format);
        let no_texture = bind_texture(&device, &texture_layout, &create_texture(&device, 1, 1));
        let instance_buffer = create_buffer(&device, 1 << 16);
        let vertex_buffer = create_buffer(&device, 1 << 16);

        Ok(Self {
            device,
            queue,
            timer,
            pipeline,
            mesh_pipeline,
            screen,
            basics,
            texture_layout,
            instance_buffer,
            vertex_buffer,
            atlas,
            places: HashMap::new(),
            free: Point { x: 0, y: 0 },
            row_height: 0,
            texture: (0, no_texture),
            pictures: Pictures::default(),
            frame: Frame::default(),
        })
    }

    /// Get everything into graphics memory. Returns false if nothing changed since the
    /// last frame, so that there is no need to paint.
    pub fn prepare(&mut self, commands: &[Command]) -> bool {
        self.pictures.update(&self.device, &self.texture_layout);
        let frame = self.translate(commands).or_else(|| {
            // The atlas is full, probably of letters in sizes no longer used.
            self.places.clear();
            self.free = Point { x: 0, y: 0 };
            self.row_height = 0;
            self.translate(commands)
        });
        let frame = frame.unwrap_or_default();
        if frame == self.frame {
            return false;
        }
        if let Some((_, _, mesh)) = frame.meshes.first()
            && self.texture.0 != mesh.texture.version
        {
            let (width, height) = (mesh.texture.width as i32, mesh.texture.height() as i32);
            let texture = create_texture(&self.device, width, height);
            self.upload(
                &texture,
                Area { x: 0, y: 0, width, height },
                mesh.texture.pixels.as_flattened(),
            );
            let group = bind_texture(&self.device, &self.texture_layout, &texture);
            self.texture = (mesh.texture.version, group);
        }
        self.frame = frame;
        true
    }

    /// Paint the next frame even if it is the same.
    pub fn forget(&mut self) {
        self.frame = Frame::default();
    }

    /// Returns `None` if the atlas is too small.
    fn translate(&mut self, commands: &[Command]) -> Option<Frame> {
        let mut frame = Frame::default();
        for Command { bounds, color, shape } in commands {
            let mut data = [0; 6];
            let kind = match shape {
                Shape::Rectangle => 0,
                Shape::Mask(mask) => {
                    let pixels =
                        mask.strengths.iter().flat_map(|&strength| [255, 255, 255, strength]);
                    let place = self.place(mask.hash, mask.width, pixels)?;
                    data[..2].copy_from_slice(&[place.x, place.y]);
                    1
                }
                Shape::Mesh(mesh) => {
                    let before = frame.instances.len() as u32;
                    frame.meshes.push((before, *bounds, mesh.clone()));
                    continue;
                }
                Shape::Triangle([a, b, c]) => {
                    data = [a.x, a.y, b.x, b.y, c.x, c.y];
                    2
                }
                Shape::Nebula(milliseconds) => {
                    data[0] = *milliseconds;
                    3
                }
                Shape::Drum(_, grooves) => {
                    data[..2].copy_from_slice(grooves);
                    5
                }
                Shape::Card(card) => {
                    let mask = &card.mask;
                    let pixels =
                        mask.strengths.iter().flat_map(|&strength| [255, 255, 255, strength]);
                    let place = self.place(mask.hash, mask.width, pixels)?;
                    let size = mask.width << 16 | (mask.strengths.len() / mask.width);
                    let drum = card.drum.area;
                    data = [place.x, place.y, size as i32, card.angle, drum.y, drum.height];
                    6
                }
                Shape::Picture(id) => {
                    frame.pictures.push((frame.instances.len() as u32, *id));
                    // Makes frames with different pictures different.
                    data[..2].copy_from_slice(&[id.0 as i32, id.1 as i32]);
                    4
                }
            };
            let [a, b, c, d, e, f] = data;
            let Area { x, y, width, height } = *bounds;
            frame.instances.push([x, y, width, height, a, b, c, d, e, f, *color as i32, kind]);
        }
        Some(frame)
    }

    /// Where something is in the atlas; adds it if necessary.
    fn place(
        &mut self,
        hash: u64,
        width: usize,
        pixels: impl Iterator<Item = u8>,
    ) -> Option<Point> {
        if let Some(&place) = self.places.get(&hash) {
            return Some(place);
        }
        let bytes: Vec<u8> = pixels.collect();
        let width = width as i32;
        let height = bytes.len() as i32 / 4 / width.max(1);
        if self.free.x + width > ATLAS {
            self.free = Point { x: 0, y: self.free.y + self.row_height };
            self.row_height = 0;
        }
        if width > ATLAS || self.free.y + height > ATLAS {
            return None;
        }
        let place = self.free;
        if width > 0 && height > 0 {
            self.upload(&self.atlas, Area { x: place.x, y: place.y, width, height }, &bytes);
        }
        self.free.x += width;
        self.row_height = self.row_height.max(height);
        self.places.insert(hash, place);
        Some(place)
    }

    fn upload(&self, texture: &wgpu::Texture, area: Area, bytes: &[u8]) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x: area.x as u32, y: area.y as u32, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(area.width as u32 * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: area.width as u32,
                height: area.height as u32,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn paint(&mut self, target: &wgpu::Texture) {
        let size = [target.width() as f32, target.height() as f32, 0.0, 0.0];
        self.queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&size));
        let instances = bytemuck::cast_slice(&self.frame.instances);
        write(&self.device, &self.queue, &mut self.instance_buffer, instances);
        let mut vertices: Vec<Vertex> = Vec::new();
        for (_, _, mesh) in &self.frame.meshes {
            vertices.extend(&mesh.vertices);
        }
        write(&self.device, &self.queue, &mut self.vertex_buffer, bytemuck::cast_slice(&vertices));

        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.create_view(&Default::default()),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                timestamp_writes: self.timer.as_mut().and_then(|timer| timer.begin(&self.device)),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.basics, &[]);
            pass.set_bind_group(1, &self.texture.1, &[]);
            let screen =
                Area { x: 0, y: 0, width: target.width() as i32, height: target.height() as i32 };
            let mut pictures = self.frame.pictures.iter().peekable();
            let mut draw_instances = |pass: &mut wgpu::RenderPass, range: std::ops::Range<u32>| {
                pass.set_pipeline(&self.pipeline);
                pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
                pass.set_scissor_rect(0, 0, target.width(), target.height());
                let mut start = range.start;
                while let Some((at, id)) = pictures.next_if(|(at, _)| *at < range.end) {
                    pass.draw(0..4, start..*at);
                    if let Some(picture) = self.pictures.get(id) {
                        pass.set_bind_group(1, picture, &[]);
                        pass.draw(0..4, *at..at + 1);
                        pass.set_bind_group(1, &self.texture.1, &[]);
                    }
                    start = at + 1;
                }
                pass.draw(0..4, start..range.end);
            };
            // Only meshes and pictures interrupt drawing everything in one go.
            let (mut instance, mut vertex) = (0, 0);
            for (before, bounds, mesh) in &self.frame.meshes {
                draw_instances(&mut pass, instance..*before);
                instance = *before;
                let end = vertex + mesh.vertices.len() as u32;
                let Area { x, y, width, height } = bounds.overlap(screen);
                pass.set_pipeline(&self.mesh_pipeline);
                pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                pass.set_scissor_rect(x as u32, y as u32, width as u32, height as u32);
                pass.draw(vertex..end, 0..1);
                vertex = end;
            }
            draw_instances(&mut pass, instance..self.frame.instances.len() as u32);
        }
        if let Some(timer) = &self.timer {
            timer.end(&mut encoder);
        }
        self.queue.submit([encoder.finish()]);
    }
}
