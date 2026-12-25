use anyhow::{anyhow, Result};
use glutin::config::{ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext};
use glutin::display::GetGlDisplay;
use glutin::prelude::{GlDisplay, NotCurrentGlContext};
use glutin::surface::{
    GlSurface, Surface as GlWindowSurface, SurfaceAttributesBuilder, SwapInterval, WindowSurface,
};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use skia_safe::gpu::gl::{FramebufferInfo, Interface};
use skia_safe::gpu::{
    backend_render_targets, direct_contexts, surfaces, DirectContext, SurfaceOrigin,
};
use skia_safe::{Canvas, ColorType, Size, Surface};
use std::ffi::CString;
use std::num::NonZeroU32;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

/// Platform GPU backend wrapping a glutin OpenGL window and Skia `DirectContext`.
pub struct GpuSurface {
    window: Window,
    gl_surface: GlWindowSurface<WindowSurface>,
    gl_context: PossiblyCurrentContext,
    gr_context: DirectContext,
    skia_surface: Surface,
    fb_info: FramebufferInfo,
    num_samples: usize,
    stencil_size: usize,
}

impl GpuSurface {
    pub fn create(event_loop: &ActiveEventLoop, title: &str) -> Result<Self> {
        let window_attrs = WindowAttributes::default()
            .with_title(title)
            .with_inner_size(LogicalSize::new(1280.0, 720.0));
        let template = ConfigTemplateBuilder::new()
            .with_alpha_size(8)
            .with_stencil_size(8);

        let (window, gl_config) = DisplayBuilder::new()
            .with_window_attributes(Some(window_attrs))
            .build(event_loop, template, |configs| {
                configs
                    .reduce(|acc, c| {
                        if c.num_samples() > acc.num_samples() {
                            c
                        } else {
                            acc
                        }
                    })
                    .expect("no matching GL config")
            })
            .map_err(|e| anyhow!("failed to build GL window: {e}"))?;

        let window = window.ok_or_else(|| anyhow!("DisplayBuilder did not create a window"))?;
        let raw_handle = window.window_handle()?.as_raw();
        let gl_display = gl_config.display();

        let ctx_attrs = ContextAttributesBuilder::new().build(Some(raw_handle));
        let fallback_attrs = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::Gles(None))
            .build(Some(raw_handle));

        let not_current = unsafe {
            gl_display
                .create_context(&gl_config, &ctx_attrs)
                .or_else(|_| gl_display.create_context(&gl_config, &fallback_attrs))
        }?;

        let attrs = window.build_surface_attributes(SurfaceAttributesBuilder::default())?;
        let gl_surface = unsafe { gl_display.create_window_surface(&gl_config, &attrs) }?;
        let gl_context = not_current.make_current(&gl_surface)?;

        // Enable vsync so animation frames do not spin uncapped on drivers without default sync.
        let _ = gl_surface.set_swap_interval(
            &gl_context,
            SwapInterval::Wait(NonZeroU32::new(1).expect("non-zero")),
        );

        gl::load_with(|s| {
            let cstr = CString::new(s).expect("valid GL symbol");
            gl_display.get_proc_address(&cstr)
        });

        let interface = Interface::new_load_with(|name| {
            if name == "eglGetCurrentDisplay" {
                return std::ptr::null();
            }
            let cstr = CString::new(name).expect("valid GL symbol");
            gl_display.get_proc_address(&cstr)
        })
        .ok_or_else(|| anyhow!("failed to create Skia GL interface"))?;

        let mut gr_context = direct_contexts::make_gl(interface, None)
            .ok_or_else(|| anyhow!("failed to create Skia DirectContext"))?;

        let mut fboid: gl::types::GLint = 0;
        unsafe { gl::GetIntegerv(gl::FRAMEBUFFER_BINDING, &mut fboid) };
        let fb_info = FramebufferInfo {
            fboid: fboid as u32,
            format: skia_safe::gpu::gl::Format::RGBA8.into(),
            ..Default::default()
        };
        let num_samples = gl_config.num_samples() as usize;
        let stencil_size = gl_config.stencil_size() as usize;
        let size = window.inner_size();
        let skia_surface = Self::wrap_framebuffer(
            &mut gr_context,
            fb_info,
            num_samples,
            stencil_size,
            size.width.max(1) as i32,
            size.height.max(1) as i32,
        )?;

        Ok(Self {
            window,
            gl_surface,
            gl_context,
            gr_context,
            skia_surface,
            fb_info,
            num_samples,
            stencil_size,
        })
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn logical_size(&self) -> Size {
        let scale = self.window.scale_factor() as f32;
        let phys = self.window.inner_size();
        Size::new(
            (phys.width as f32 / scale).max(1.0),
            (phys.height as f32 / scale).max(1.0),
        )
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let (Some(w), Some(h)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return;
        };
        self.gl_surface.resize(&self.gl_context, w, h);
        if let Ok(surface) = Self::wrap_framebuffer(
            &mut self.gr_context,
            self.fb_info,
            self.num_samples,
            self.stencil_size,
            width as i32,
            height as i32,
        ) {
            self.skia_surface = surface;
        }
    }

    pub fn draw_and_present(&mut self, draw: impl FnOnce(&Canvas, f32)) {
        let scale = self.window.scale_factor() as f32;
        let canvas = self.skia_surface.canvas();
        canvas.save();
        canvas.scale((scale, scale));
        draw(canvas, scale);
        canvas.restore();
        self.gr_context.flush_and_submit();
        let _ = self.gl_surface.swap_buffers(&self.gl_context);
    }

    fn wrap_framebuffer(
        gr_context: &mut DirectContext,
        fb_info: FramebufferInfo,
        num_samples: usize,
        stencil_size: usize,
        width: i32,
        height: i32,
    ) -> Result<Surface> {
        let target = backend_render_targets::make_gl(
            (width, height),
            num_samples,
            stencil_size,
            fb_info,
        );
        surfaces::wrap_backend_render_target(
            gr_context,
            &target,
            SurfaceOrigin::BottomLeft,
            ColorType::RGBA8888,
            None,
            None,
        )
        .ok_or_else(|| anyhow!("failed to wrap GL framebuffer as Skia surface"))
    }
}
