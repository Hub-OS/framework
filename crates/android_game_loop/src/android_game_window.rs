use crate::AndroidPlatformApp;
use crate::window_handle::AndroidWindowHandle;
use framework_core::common::GameWindow;
use framework_core::graphics::{Color, GraphicsContext, HasGraphicsContext, RenderTarget, wgpu};
use framework_core::runtime::{GameWindowConfig, GameWindowLifecycle, GameWindowSurface};
use math::{IVec2, Rect, UVec2};

pub(crate) struct AndroidGameWindow {
    pub(crate) app: AndroidPlatformApp,
    graphics: GraphicsContext,
    surface: Option<wgpu::Surface<'static>>,
    surface_config: wgpu::SurfaceConfiguration,
    position: IVec2,
    size: UVec2,
    resolution: UVec2,
    locked_resolution: bool,
    integer_scaling: bool,
    fullscreen: bool,
    clear_color: Option<Color>,
}

impl AndroidGameWindow {
    pub(crate) async fn new(
        mut window_config: GameWindowConfig<AndroidPlatformApp>,
    ) -> anyhow::Result<Self> {
        let app = window_config.platform_app.take().unwrap();
        let window = app.native_window().unwrap();
        let window_handle = AndroidWindowHandle::from(window.clone());

        let wgpu_instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::all()),
            flags: wgpu::InstanceFlags::empty(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: Default::default(),
            display: None,
        });
        let surface = wgpu_instance.create_surface(window_handle).unwrap();
        let mut graphics = GraphicsContext::new(wgpu_instance, Some(&surface)).await?;

        let adapter = graphics.adapter();
        let device = graphics.device();

        let window_size = window_config.size;
        let width = window_size.x;
        let height = window_size.y;

        let mut surface_config = surface
            .get_default_config(adapter, width, height)
            .expect("Surface unsupported by adapter");

        surface_config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(device, &surface_config);
        graphics.set_default_texture_format(surface_config.format);

        Ok(Self {
            app,
            graphics,
            surface: Some(surface),
            surface_config,
            position: Default::default(),
            size: window_config.size,
            resolution: window_config.resolution.unwrap_or(window_config.size),
            locked_resolution: window_config.resolution.is_some(),
            integer_scaling: window_config.integer_scaling,
            fullscreen: false,
            clear_color: Some(Color::TRANSPARENT),
        })
    }
}

impl HasGraphicsContext for AndroidGameWindow {
    fn graphics(&self) -> &GraphicsContext {
        &self.graphics
    }
}

impl GameWindowLifecycle for AndroidGameWindow {
    fn rebuild_surface(&mut self) {
        std::mem::drop(self.surface.take());

        let Some(window) = self.app.native_window() else {
            return;
        };

        let graphics = self.graphics();
        let instance = graphics.wgpu_instance();
        let device = graphics.device();

        let window_handle = AndroidWindowHandle::from(window.clone());

        if let Ok(surface) = instance.create_surface(window_handle) {
            surface.configure(device, &self.surface_config);
            self.surface = Some(surface);
        }
    }

    fn reconfigure_surface(&mut self) {
        let Some(window) = self.app.native_window() else {
            return;
        };

        self.surface_config.width = window.width() as _;
        self.surface_config.height = window.height() as _;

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

    fn return_render_target(&mut self, _render_target: RenderTarget) {}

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
    }

    fn set_accepting_text_input(&mut self, accept: bool) {
        if accept {
            android::util::show_ime(&self.app);
        } else {
            android::util::hide_ime(&self.app);
        }
    }

    fn set_ime_cursor_area(&mut self, _rect: Rect) {}
}

impl GameWindow for AndroidGameWindow {
    fn position(&self) -> IVec2 {
        self.position
    }

    fn set_position(&mut self, _position: IVec2) {
        log::warn!("AndroidGameWindow::set_position() is unimplemented");
    }

    fn maximized(&self) -> bool {
        true
    }

    fn set_maximized(&mut self, _maximized: bool) {}

    fn fullscreen(&self) -> bool {
        self.fullscreen
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        if fullscreen {
            android::util::hide_system_bars(&self.app);
        } else {
            android::util::show_system_bars(&self.app);
        }

        self.fullscreen = fullscreen;
    }

    fn size(&self) -> UVec2 {
        self.size
    }

    fn request_size(&mut self, _size: UVec2) {
        log::warn!("AndroidGameWindow::request_size() is unimplemented");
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

    fn set_title(&mut self, _title: &str) {
        log::warn!("AndroidGameWindow::set_title() is unimplemented");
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

    fn ime_height(&self) -> i32 {
        android::util::get_ime_height(&self.app)
    }
}

use framework_core::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

impl HasWindowHandle for AndroidGameWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // todo: store a copy of self.app.native_window()
        // do we need to also call self.app.native_window() every call to make sure it's still safe to use?
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for AndroidGameWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::android())
    }
}
