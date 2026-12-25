//! How the graphics card runs the two programs in `painter.wgsl`.

use super::painter::Instance;
use crate::canvas::Vertex;

/// One for commands that are a rectangle each, and one for meshes.
pub fn create_pipelines(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> (wgpu::RenderPipeline, wgpu::RenderPipeline) {
    let numbers = wgpu::vertex_attr_array![0 => Sint32x4, 1 => Sint32x4, 2 => Sint32x4];
    let corners = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
    let create = |names: [&str; 2], buffer, topology, blend| {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some(names[0]),
                compilation_options: Default::default(),
                buffers: &[Some(buffer)],
            },
            primitive: wgpu::PrimitiveState { topology, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some(names[1]),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    };
    let commands = create(
        ["vertex", "fragment"],
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Instance>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &numbers,
        },
        wgpu::PrimitiveTopology::TriangleStrip,
        wgpu::BlendState::ALPHA_BLENDING,
    );
    let meshes = create(
        ["mesh_vertex", "mesh_fragment"],
        wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &corners,
        },
        wgpu::PrimitiveTopology::TriangleList,
        wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
    );
    (commands, meshes)
}
