use crate::WinitPlatformApp;
use cfg_macros::*;
use framework_core::common::GameWindow;
use framework_core::graphics::{wgpu, Color, GraphicsContext, HasGraphicsContext, RenderTarget};
use framework_core::runtime::{GameWindowConfig, GameWindowLifecycle, GameWindowSurface};
use math::*;
use std::sync::Arc;
use winit::dpi::{PhysicalPosition, PhysicalSize};

const DEFAULT_IME_CURSOR_AREA: Rect = Rect::new(-1.0, 1.0, 0.0, 0.0);

pub struct WinitGameWindow {
    window: Arc<winit::window::Window>,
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
    #[allow(dead_code)]
    platform_app: Option<WinitPlatformApp>,
}

impl WinitGameWindow {
    pub(crate) async fn from_window_and_config(
        owned_display_handle: winit::event_loop::OwnedDisplayHandle,
        window: winit::window::Window,
        window_config: GameWindowConfig<WinitPlatformApp>,
    ) -> anyhow::Result<Self> {
        let window = Arc::new(window);
        let position = window.outer_position().unwrap_or_default();

        let wgpu_instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::all()),
            flags: wgpu::InstanceFlags::empty(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            backend_options: Default::default(),
            display: Some(Box::new(owned_display_handle)),
        });
        let surface = wgpu_instance.create_surface(window.clone()).unwrap();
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
            window,
            graphics,
            surface: Some(surface),
            surface_config,
            position: IVec2::new(position.x, position.y),
            size: window_config.size,
            resolution: window_config.resolution.unwrap_or(window_config.size),
            locked_resolution: window_config.resolution.is_some(),
            integer_scaling: window_config.integer_scaling,
            clear_color: Some(Color::TRANSPARENT),
            ime_cursor_area: DEFAULT_IME_CURSOR_AREA,
            platform_app: window_config.platform_app,
        })
    }
}

impl HasGraphicsContext for WinitGameWindow {
    fn graphics(&self) -> &GraphicsContext {
        &self.graphics
    }
}

impl GameWindowLifecycle for WinitGameWindow {
    fn rebuild_surface(&mut self) {
        std::mem::drop(self.surface.take());

        let graphics = self.graphics();
        let instance = graphics.wgpu_instance();
        let device = graphics.device();

        if let Ok(surface) = instance.create_surface(self.window.clone()) {
            surface.configure(device, &self.surface_config);
            self.surface = Some(surface);
        }
    }

    fn reconfigure_surface(&mut self) {
        let size = self.window.inner_size();
        self.surface_config.width = size.width.max(1) as _;
        self.surface_config.height = size.height.max(1) as _;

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

    fn resized(&mut self, mut size: UVec2) {
        if cfg_web!() {
            // use logical size on web to avoid scaling issues,
            // as the canvas uses logical size
            let scale_factor = self.window.scale_factor();
            let logical_size = self.window.inner_size().to_logical(scale_factor);

            size = UVec2::new(logical_size.width, logical_size.height);
        }

        self.size = size;

        if !self.locked_resolution {
            self.resolution = size;
        }

        self.surface_config.width = size.x.max(1);
        self.surface_config.height = size.y.max(1);

        if let Some(surface) = &self.surface {
            let device = self.graphics().device();
            surface.configure(device, &self.surface_config)
        }

        self.set_ime_cursor_area(self.ime_cursor_area);
    }

    fn set_accepting_text_input(&mut self, accept: bool) {
        cfg_android!({
            if let Some(app) = &self.platform_app {
                if accept {
                    android::util::show_ime(app);
                } else {
                    android::util::hide_ime(app);
                }
            }
        });

        cfg_desktop_and_web!({
            self.window.set_ime_allowed(accept);
        });

        if accept {
            // reapply
            self.set_ime_cursor_area(self.ime_cursor_area);
        } else {
            self.ime_cursor_area = DEFAULT_IME_CURSOR_AREA;
        }
    }

    fn set_ime_cursor_area(&mut self, mut rect: Rect) {
        self.ime_cursor_area = rect;

        rect.set_position(rect.position() * Vec2::new(0.5, -0.5) + 0.5);
        rect *= self.resolution.as_vec2();
        rect *= self.render_scale();

        let position = PhysicalPosition::new(rect.x, rect.y);
        let size = PhysicalSize::new(rect.width, rect.height);
        self.window.set_ime_cursor_area(position, size);
    }
}

impl GameWindow for WinitGameWindow {
    fn position(&self) -> IVec2 {
        self.position
    }

    fn set_position(&mut self, position: IVec2) {
        use winit::dpi::LogicalPosition;
        self.window
            .set_outer_position(LogicalPosition::new(position.x, position.y));
        self.position = position;
    }

    fn maximized(&self) -> bool {
        self.window.is_maximized()
    }

    fn set_maximized(&mut self, maximized: bool) {
        self.window.set_maximized(maximized);
    }

    fn fullscreen(&self) -> bool {
        self.window.fullscreen().is_some()
    }

    fn set_fullscreen(&mut self, fullscreen: bool) {
        use winit::window::Fullscreen;

        let mode = if fullscreen {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        };

        self.window.set_fullscreen(mode);

        cfg_android!({
            if let Some(app) = &self.platform_app {
                if fullscreen {
                    android::util::hide_system_bars(app)
                } else {
                    android::util::show_system_bars(app)
                }
            }
        });
    }

    fn size(&self) -> UVec2 {
        self.size
    }

    fn request_size(&mut self, size: UVec2) {
        let requested_size = PhysicalSize::new(size.x, size.y);

        if let Some(size) = self.window.request_inner_size(requested_size) {
            self.size = UVec2::new(size.width, size.height);
        }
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
        self.window.set_title(title);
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
        cfg_android!({
            if let Some(app) = &self.platform_app {
                return android::util::get_ime_height(app);
            }
        });

        0
    }
}

use framework_core::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

impl HasWindowHandle for WinitGameWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.window.window_handle()
    }
}

impl HasDisplayHandle for WinitGameWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.window.display_handle()
    }
}
