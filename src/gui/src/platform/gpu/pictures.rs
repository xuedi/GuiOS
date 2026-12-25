//! Pictures that another program draws with the same graphics card. They are shown right
//! from where they are, without copying them.

use std::cell::RefCell;
use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::rc::Rc;

use super::resources::bind_texture;
use crate::web::PictureId;
use crate::web::protocol::Picture;

/// Where others put pictures for the painter.
pub type Shelf = Rc<RefCell<Changes>>;

/// Since the last frame.
#[derive(Default)]
pub struct Changes {
    /// Each with the memory that it is in.
    pub new: Vec<(PictureId, Picture, OwnedFd)>,
    pub gone: Vec<PictureId>,
}

#[derive(Default)]
pub struct Pictures {
    pub shelf: Shelf,
    ready: HashMap<PictureId, wgpu::BindGroup>,
}

impl Pictures {
    pub fn update(&mut self, device: &wgpu::Device, layout: &wgpu::BindGroupLayout) {
        let Changes { new, gone } = self.shelf.take();
        for (id, picture, memory) in new {
            match import(device, &picture, memory) {
                Ok(texture) => {
                    self.ready.insert(id, bind_texture(device, layout, &texture));
                }
                Err(error) => println!("gui: cannot show a picture of the browser: {error}"),
            }
        }
        for id in gone {
            self.ready.remove(&id);
        }
    }

    pub fn get(&self, id: &PictureId) -> Option<&wgpu::BindGroup> {
        self.ready.get(id)
    }
}

fn import(
    device: &wgpu::Device,
    picture: &Picture,
    memory: OwnedFd,
) -> Result<wgpu::Texture, String> {
    let size =
        wgpu::Extent3d { width: picture.width, height: picture.height, depth_or_array_layers: 1 };
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let dimension = wgpu::TextureDimension::D2;
    let description = wgpu::hal::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format,
        usage: wgpu::TextureUses::RESOURCE,
        memory_flags: wgpu::hal::MemoryFlags::empty(),
        view_formats: Vec::new(),
        texture_binding_view_dimension: None,
    };
    let (stride, offset) = (picture.stride.into(), picture.offset.into());
    // SAFETY: whoever put it on the shelf has checked that it is large enough. The driver
    // refuses a layout that it does not know.
    let texture = unsafe {
        let vulkan = device.as_hal::<wgpu::hal::api::Vulkan>().ok_or("no Vulkan")?;
        vulkan.texture_from_dmabuf_fd(memory, &description, picture.modifier, stride, offset)
    }
    .map_err(|error| error.to_string())?;
    let description = wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    };
    // SAFETY: it was made with this device and this description, and the other program has
    // drawn on it or will before it is shown.
    Ok(unsafe {
        device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(
            texture,
            &description,
            wgpu::TextureUses::RESOURCE,
            true,
        )
    })
}
