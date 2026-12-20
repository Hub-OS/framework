use crate::Sdl2PlatformApp;
use framework_core::graphics::{Color, GraphicsContext, HasGraphicsContext, RenderTarget, wgpu};
use framework_core::runtime::{GameWindowConfig, GameWindowSurface};
use framework_core::{common::GameWindow, runtime::GameWindowLifecycle};
use math::*;

const DEFAULT_IME_CURSOR_AREA: Rect = Rect::new(-1.0, 1.0, 0.0, 0.0);

pub struct Sdl2GameWindow {
    window: sdl2::video::Window,
    graphics: GraphicsContext,
    surface: Option<wgpu::Surface<'static>>,
    surface_config: wgpu::SurfaceConfiguration,
    position: IVec2,
    size: UVec2,
    resolution: UVec2,
    locked_resolution: bool,
    integer_scaling: bool,
    clear_color: Option<Color>,
    ime_cursor_area: Rect,
}

impl Sdl2GameWindow {
    pub(crate) async fn from_window_and_config(
        window: sdl2::video::Window,
        window_config: GameWindowConfig<Sdl2PlatformApp>,
    ) -> anyhow::Result<Self> {
        let position = window.position().into();
        let size = window.size().into();

        let wgpu_instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: Default::default(),
            flags: wgpu::InstanceFlags::empty(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: Default::default(),
            display: None,
        });

        let surface = wgpu_instance.create_surface(SyncWindow(window.clone()))?;
        let mut graphics = GraphicsContext::new(wgpu_instance, Some(&surface)).await?;

        let adapter = graphics.adapter();
        let device = graphics.device();

        let window_size = window.size();
        let width = window_size.0;
        let height = window_size.1;

        let mut surface_config = surface
            .get_default_config(adapter, width, height)
            .expect("Surface unsupported by adapter");

        surface_config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(device, &surface_config);
        graphics.set_default_texture_format(surface_config.format);

        Ok(Self {
            window,
            graphics,
            surface: Some(surface),
            surface_config,
            position,
            size,
            locked_resolution: window_config.resolution.is_some(),
            integer_scaling: window_config.integer_scaling,
            resolution: window_config.resolution.unwrap_or(size),
            clear_color: Some(Color::TRANSPARENT),
            ime_cursor_area: DEFAULT_IME_CURSOR_AREA,
        })
    }

    pub(crate) fn id(&self) -> u32 {
        self.window.id()
    }
}

impl HasGraphicsContext for Sdl2GameWindow {
    fn graphics(&self) -> &GraphicsContext {
        &self.graphics
    }
}

impl GameWindowLifecycle for Sdl2GameWindow {
    fn rebuild_surface(&mut self) {
        std::mem::drop(self.surface.take());

        let graphics = self.graphics();
        let instance = graphics.wgpu_instance();
        let device = graphics.device();

        if let Ok(surface) = instance.create_surface(SyncWindow(self.window.clone())) {
            surface.configure(device, &self.surface_config);
            self.surface = Some(surface);
        }
    }

    fn reconfigure_surface(&mut self) {
        let (width, height) = self.window.size();
        self.surface_config.width = width;
        self.surface_config.height = height;

        if let Some(surface) = &self.surface {
            let device = self.graphics().device();
            surface.configure(device, &self.surface_config);
        }
    }

    fn acquire_render_target(&mut self) -> GameWindowSurface {
        if let Some(surface) = &self.surface {
            GameWindowSurface::SurfaceTexture(surface.get_current_texture())
        } else {
            GameWindowSurface::None
        }
    }

    fn return_render_target(&mut self, _target: RenderTarget) {}

    fn moved(&mut self, position: IVec2) {
        self.position = position;
    }

    fn resized(&mut self, size: UVec2) {
        self.size = size;

        if !self.locked_resolution {
            self.resolution = size;
        }

        self.surface_config.width = size.x.max(1);
        self.surface_config.height = size.y.max(1);

        if let Some(surface) = &self.surface {
            let device = self.graphics().device();
            surface.configure(device, &self.surface_config);
        }

        self.set_ime_cursor_area(self.ime_cursor_area);
    }

    fn set_accepting_text_input(&mut self, accept: bool) {
        let text_input = self.window.subsystem().text_input();

        if accept {
            text_input.start();
        } else {
            text_input.stop();
            self.ime_cursor_area = DEFAULT_IME_CURSOR_AREA;
        }
    }

    fn set_ime_cursor_area(&mut self, mut rect: Rect) {
        self.ime_cursor_area = rect;

        rect.set_position(rect.position() * Vec2::new(0.5, -0.5) + 0.5);
        rect *= self.resolution.as_vec2();
        rect *= self.render_scale();

        let text_input = self.window.subsystem().text_input();
        text_input.set_rect(sdl2::rect::Rect::new(
            rect.x as _,
            rect.y as _,
            rect.width as _,
            rect.height as _,
        ));
    }
}

impl GameWindow for Sdl2GameWindow {
    fn position(&self) -> IVec2 {
        self.position
    }

    fn set_position(&mut self, position: IVec2) {
        use sdl2::video::WindowPos;
        self.window.set_position(
            WindowPos::Positioned(position.x),
            WindowPos::Positioned(position.y),
        );
        self.position = position;
    }

    fn maximized(&self) -> bool {
        self.window.is_maximized()
    }

    fn set_maximized(&mut self, maximized: bool) {
        if maximized {
            self.window.maximize();
        } else {
            self.window.restore();
        }
    }

    fn fullscreen(&self) -> bool {
        use sdl2::video::FullscreenType;

        !matches!(self.window.fullscreen_state(), FullscreenType::Off)
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        use sdl2::video::FullscreenType;

        let mode = if fullscreen {
            FullscreenType::Desktop
        } else {
            FullscreenType::Off
        };

        let _ = self.window.set_fullscreen(mode);
    }

    fn request_size(&mut self, size: UVec2) {
        let _ = self.window.set_size(size.x, size.y);

        let (w, h) = self.window.size();
        let size = UVec2::new(w, h);
        self.resized(size);
    }

    fn size(&self) -> UVec2 {
        self.size
    }

    fn has_locked_resolution(&self) -> bool {
        self.locked_resolution
    }

    fn lock_resolution(&mut self, resolution: UVec2) {
        self.resolution = resolution;
        self.locked_resolution = true;
    }

    fn unlock_resolution(&mut self) {
        self.resolution = self.size;
        self.locked_resolution = false;
    }

    fn resolution(&self) -> UVec2 {
        self.resolution
    }

    fn integer_scaling(&self) -> bool {
        self.integer_scaling
    }

    fn set_integer_scaling(&mut self, value: bool) {
        self.integer_scaling = value;
    }

    fn set_title(&mut self, title: &str) {
        let _ = self.window.set_title(title);
    }

    fn clear_color(&self) -> Option<Color> {
        self.clear_color
    }

    fn set_clear_color(&mut self, color: Option<Color>) {
        self.clear_color = color
    }

    fn vsync_enabled(&self) -> bool {
        self.surface_config.present_mode == wgpu::PresentMode::AutoVsync
    }

    fn set_vsync_enabled(&mut self, enabled: bool) {
        self.surface_config.present_mode = if enabled {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };

        if let Some(surface) = &self.surface {
            let device = self.graphics().device();
            surface.configure(device, &self.surface_config);
        }
    }
}

use framework_core::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

impl HasWindowHandle for Sdl2GameWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.window.window_handle()
    }
}

impl HasDisplayHandle for Sdl2GameWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.window.display_handle()
    }
}

// modified from https://github.com/vhspace/sdl3-rs/blob/master/examples/raw-window-handle-with-wgpu/main.rs
struct SyncWindow(sdl2::video::Window);

unsafe impl Send for SyncWindow {}
unsafe impl Sync for SyncWindow {}

impl HasWindowHandle for SyncWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for SyncWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}
