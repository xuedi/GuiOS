//! The pictures that Servo draws on. They are textures of OpenGL, which Mesa translates to
//! Vulkan, in memory that GuiOS can show without copying it.

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::io;
use std::os::fd::{FromRawFd, OwnedFd};
use std::rc::Rc;
use std::sync::Arc;

use dpi::PhysicalSize;
use gleam::gl::{self, Gl};
use khronos_egl as egl;
use servo::{DeviceIntRect, RenderingContext, RgbaImage};

use crate::protocol::Picture;

/// One is shown, one waits to be shown and one is drawn on.
const COUNT: usize = 3;

/// Numbers from the extensions of EGL that are needed here.
const SURFACELESS: egl::Enum = 0x31DD;
const GL_TEXTURE_2D: egl::Enum = 0x30B1;

type ExportQuery =
    extern "system" fn(*mut c_void, *mut c_void, *mut i32, *mut i32, *mut u64) -> egl::Boolean;
type Export =
    extern "system" fn(*mut c_void, *mut c_void, *mut i32, *mut i32, *mut i32) -> egl::Boolean;

pub struct Surface {
    egl: egl::DynamicInstance<egl::EGL1_5>,
    display: egl::Display,
    context: egl::Context,
    export_query: ExportQuery,
    export: Export,
    gleam: Rc<dyn Gl>,
    glow: Arc<glow::Context>,
    size: Cell<PhysicalSize<u32>>,
    depth: u32,
    targets: RefCell<Vec<Target>>,
    /// Index of the one to draw on.
    current: Cell<usize>,
    /// Pictures have numbers that are never used again.
    count: Cell<u32>,
}

struct Target {
    number: u32,
    framebuffer: u32,
    texture: u32,
    /// Nobody looks at it.
    free: bool,
}

impl Surface {
    /// Has no pictures before the first `renew`.
    pub fn new(size: PhysicalSize<u32>) -> io::Result<Self> {
        let failed = |error: egl::Error| io::Error::other(error.to_string());
        let egl = unsafe { egl::DynamicInstance::<egl::EGL1_5>::load_required() }
            .map_err(|error| io::Error::other(error.to_string()))?;
        let default = egl::DEFAULT_DISPLAY as *mut c_void;
        let display =
            unsafe { egl.get_platform_display(SURFACELESS, default, &[egl::ATTRIB_NONE]) }
                .map_err(failed)?;
        egl.initialize(display).map_err(failed)?;
        egl.bind_api(egl::OPENGL_API).map_err(failed)?;
        let wanted = [egl::RENDERABLE_TYPE, egl::OPENGL_BIT, egl::SURFACE_TYPE, 0, egl::NONE];
        let config = egl.choose_first_config(display, &wanted).map_err(failed)?;
        let config = config.ok_or_else(|| io::Error::other("no OpenGL"))?;
        let version = [
            egl::CONTEXT_MAJOR_VERSION,
            3,
            egl::CONTEXT_MINOR_VERSION,
            2,
            egl::CONTEXT_OPENGL_PROFILE_MASK,
            egl::CONTEXT_OPENGL_CORE_PROFILE_BIT,
            egl::NONE,
        ];
        let context = egl.create_context(display, config, None, &version).map_err(failed)?;
        egl.make_current(display, None, None, Some(context)).map_err(failed)?;

        let find = |name: &str| egl.get_proc_address(name).map_or(std::ptr::null(), |f| f as _);
        let missing = || io::Error::other("this OpenGL cannot share pictures");
        let query = egl.get_proc_address("eglExportDMABUFImageQueryMESA").ok_or_else(missing)?;
        let export = egl.get_proc_address("eglExportDMABUFImageMESA").ok_or_else(missing)?;
        // SAFETY: these are the functions with these names, as the extension
        // EGL_MESA_image_dma_buf_export describes them.
        let (export_query, export) = unsafe {
            (
                std::mem::transmute::<extern "system" fn(), ExportQuery>(query),
                std::mem::transmute::<extern "system" fn(), Export>(export),
            )
        };
        let gleam = unsafe { gl::GlFns::load_with(find) };
        let glow = Arc::new(unsafe { glow::Context::from_loader_function(find) });
        println!("browser: drawing with {}", gleam.get_string(gl::RENDERER));
        let depth = gleam.gen_renderbuffers(1)[0];
        Ok(Self {
            egl,
            display,
            context,
            export_query,
            export,
            gleam,
            glow,
            size: Cell::new(size),
            depth,
            targets: RefCell::default(),
            current: Cell::new(0),
            count: Cell::new(0),
        })
    }

    /// Replaces all pictures by ones with the current size. Returns the numbers of the old
    /// ones, and the new ones with the memory they are in.
    pub fn renew(&self) -> io::Result<(Vec<u32>, Vec<(Picture, OwnedFd)>)> {
        let gl = &self.gleam;
        let old = self.targets.take();
        for target in &old {
            gl.delete_framebuffers(&[target.framebuffer]);
            gl.delete_textures(&[target.texture]);
        }
        let (width, height) = (self.size.get().width as i32, self.size.get().height as i32);
        gl.bind_renderbuffer(gl::RENDERBUFFER, self.depth);
        gl.renderbuffer_storage(gl::RENDERBUFFER, gl::DEPTH24_STENCIL8, width, height);
        let new = (0..COUNT).map(|_| self.add()).collect::<io::Result<_>>()?;
        self.current.set(0);
        Ok((old.iter().map(|target| target.number).collect(), new))
    }

    fn add(&self) -> io::Result<(Picture, OwnedFd)> {
        let gl = &self.gleam;
        let PhysicalSize { width, height } = self.size.get();
        let texture = gl.gen_textures(1)[0];
        gl.bind_texture(gl::TEXTURE_2D, texture);
        let (format, kind) = (gl::RGBA, gl::UNSIGNED_BYTE);
        let (w, h) = (width as i32, height as i32);
        gl.tex_image_2d(gl::TEXTURE_2D, 0, gl::RGBA8 as i32, w, h, 0, format, kind, None);
        gl.tex_parameter_i(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::LINEAR as i32);
        gl.bind_texture(gl::TEXTURE_2D, 0);
        // Sharing can move it to other memory, so this comes before anything uses it.
        let (stride, offset, modifier, memory) = self.share(texture)?;

        let framebuffer = gl.gen_framebuffers(1)[0];
        gl.bind_framebuffer(gl::FRAMEBUFFER, framebuffer);
        let (color, depth) = (gl::COLOR_ATTACHMENT0, gl::DEPTH_STENCIL_ATTACHMENT);
        gl.framebuffer_texture_2d(gl::FRAMEBUFFER, color, gl::TEXTURE_2D, texture, 0);
        gl.framebuffer_renderbuffer(gl::FRAMEBUFFER, depth, gl::RENDERBUFFER, self.depth);
        if gl.check_frame_buffer_status(gl::FRAMEBUFFER) != gl::FRAMEBUFFER_COMPLETE {
            return Err(io::Error::other("cannot draw on a picture"));
        }
        self.count.set(self.count.get() + 1);
        let number = self.count.get();
        self.targets.borrow_mut().push(Target { number, framebuffer, texture, free: true });
        Ok((Picture { number, width, height, stride, offset, modifier }, memory))
    }

    fn share(&self, texture: u32) -> io::Result<(u32, u32, u64, OwnedFd)> {
        let failed = || {
            let error = self.egl.get_error();
            io::Error::other(format!("cannot share a picture: {error:?}"))
        };
        let buffer = unsafe { egl::ClientBuffer::from_ptr(texture as usize as *mut c_void) };
        let attributes = [egl::ATTRIB_NONE];
        let image = self
            .egl
            .create_image(self.display, self.context, GL_TEXTURE_2D, buffer, &attributes)
            .map_err(|_| failed())?;
        let (display, pointer) = (self.display.as_ptr(), image.as_ptr());
        let (mut format, mut planes, mut modifier) = (0, 0, 0);
        let (mut file, mut stride, mut offset) = (-1, 0, 0);
        let known = (self.export_query)(display, pointer, &mut format, &mut planes, &mut modifier);
        if known != egl::TRUE || planes != 1 {
            return Err(io::Error::other(format!("a picture in {planes} parts")));
        }
        if (self.export)(display, pointer, &mut file, &mut stride, &mut offset) != egl::TRUE {
            return Err(failed());
        }
        let _ = self.egl.destroy_image(self.display, image);
        // SAFETY: EGL just opened it for this program.
        let memory = unsafe { OwnedFd::from_raw_fd(file) };
        Ok((stride as u32, offset as u32, modifier, memory))
    }

    /// Whether there is a picture to draw on. If so, it is the one that Servo draws on.
    pub fn is_free(&self) -> bool {
        match self.targets.borrow().iter().position(|target| target.free) {
            Some(index) => {
                self.current.set(index);
                true
            }
            None => false,
        }
    }

    /// Waits until everything is drawn, and returns the number of the finished picture.
    pub fn finish(&self) -> u32 {
        self.gleam.finish();
        let target = &mut self.targets.borrow_mut()[self.current.get()];
        target.free = false;
        target.number
    }

    /// Ignores pictures that are already replaced.
    pub fn free(&self, number: u32) {
        if let Some(target) = self.targets.borrow_mut().iter_mut().find(|t| t.number == number) {
            target.free = true;
        }
    }

    fn bind(&self) {
        let targets = self.targets.borrow();
        let framebuffer = targets.get(self.current.get()).map_or(0, |target| target.framebuffer);
        self.gleam.bind_framebuffer(gl::FRAMEBUFFER, framebuffer);
    }
}

impl RenderingContext for Surface {
    fn prepare_for_rendering(&self) {
        self.bind();
    }

    fn read_to_image(&self, area: DeviceIntRect) -> Option<RgbaImage> {
        self.bind();
        let (width, height) = (area.width(), area.height());
        let (format, kind) = (gl::RGBA, gl::UNSIGNED_BYTE);
        let pixels = self.gleam.read_pixels(area.min.x, area.min.y, width, height, format, kind);
        // OpenGL begins at the bottom.
        let rows = pixels.chunks_exact(width as usize * 4).rev().flatten().copied().collect();
        RgbaImage::from_raw(width as u32, height as u32, rows)
    }

    fn size(&self) -> PhysicalSize<u32> {
        self.size.get()
    }

    /// The pictures stay the same until `renew`.
    fn resize(&self, size: PhysicalSize<u32>) {
        self.size.set(size);
    }

    fn present(&self) {}

    fn make_current(&self) -> Result<(), surfman::Error> {
        let result = self.egl.make_current(self.display, None, None, Some(self.context));
        result.map_err(|_| surfman::Error::Failed)
    }

    fn gleam_gl_api(&self) -> Rc<dyn Gl> {
        self.gleam.clone()
    }

    fn glow_gl_api(&self) -> Arc<glow::Context> {
        self.glow.clone()
    }
}
