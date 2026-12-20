use crate::common::GameWindow;
use crate::graphics::{Color, GraphicsContext, HasGraphicsContext, RenderTarget, wgpu};
use crate::runtime::{GameWindowConfig, GameWindowLifecycle, GameWindowSurface};
use math::*;

pub struct HeadlessGameWindow {
    graphics: GraphicsContext,
    render_target: Option<RenderTarget>,
    position: IVec2,
    size: UVec2,
    resolution: UVec2,
    locked_resolution: bool,
    integer_scaling: bool,
    clear_color: Option<Color>,
}

impl HeadlessGameWindow {
    pub(crate) async fn from_config(window_config: GameWindowConfig<()>) -> anyhow::Result<Self> {
        let graphics = GraphicsContext::new(wgpu::Instance::default(), None).await?;

        let size = window_config.size;
        let resolution = window_config.resolution.unwrap_or(size);
        let render_target = RenderTarget::new(&graphics, resolution);

        Ok(Self {
            graphics,
            render_target: Some(render_target),
            size: window_config.size,
            position: IVec2::new(0, 0),
            locked_resolution: window_config.resolution.is_some(),
            resolution,
            integer_scaling: window_config.integer_scaling,
            clear_color: None,
        })
    }
}

impl HasGraphicsContext for HeadlessGameWindow {
    fn graphics(&self) -> &GraphicsContext {
        &self.graphics
    }
}

impl GameWindowLifecycle for HeadlessGameWindow {
    fn rebuild_surface(&mut self) {}

    fn reconfigure_surface(&mut self) {}

    fn acquire_render_target(&mut self) -> GameWindowSurface {
        if let Some(render_target) = self.render_target.take() {
            GameWindowSurface::RenderTarget(render_target)
        } else {
            GameWindowSurface::None
        }
    }

    fn return_render_target(&mut self, render_target: RenderTarget) {
        self.render_target = Some(render_target);
    }

    fn moved(&mut self, position: IVec2) {
        self.position = position;
    }

    fn resized(&mut self, size: UVec2) {
        self.size = size;

        if !self.locked_resolution {
            self.resolution = size;
        }

        if let Some(render_target) = &mut self.render_target {
            render_target.resize(&self.graphics, self.resolution);
        }
    }

    fn set_accepting_text_input(&mut self, _accept: bool) {}
    fn set_ime_cursor_area(&mut self, _area: Rect) {}
}

impl GameWindow for HeadlessGameWindow {
    fn position(&self) -> IVec2 {
        self.position
    }

    fn set_position(&mut self, position: IVec2) {
        self.position = position;
    }

    fn maximized(&self) -> bool {
        false
    }

    fn set_maximized(&mut self, _maximized: bool) {}

    fn fullscreen(&self) -> bool {
        false
    }

    fn set_fullscreen(&mut self, _fullscreen: bool) {}

    fn size(&self) -> UVec2 {
        self.size
    }

    fn request_size(&mut self, size: UVec2) {
        self.size = size;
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

    fn set_title(&mut self, _title: &str) {}

    fn clear_color(&self) -> Option<Color> {
        self.clear_color
    }

    fn set_clear_color(&mut self, color: Option<Color>) {
        self.clear_color = color;
    }

    fn vsync_enabled(&self) -> bool {
        false
    }

    fn set_vsync_enabled(&mut self, _enabled: bool) {}
}

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

impl HasWindowHandle for HeadlessGameWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for HeadlessGameWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}
