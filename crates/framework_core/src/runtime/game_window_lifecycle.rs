use crate::common::GameWindow;
use crate::graphics::{HasGraphicsContext, RenderTarget};
use math::*;

pub trait GameWindowLifecycle: GameWindow + HasGraphicsContext {
    fn rebuild_surface(&mut self);

    fn reconfigure_surface(&mut self);

    fn acquire_render_target(&mut self) -> GameWindowSurface;

    fn return_render_target(&mut self, render_target: RenderTarget);

    /// Called by GameIO to update tracked position
    fn moved(&mut self, position: IVec2);

    /// Called by GameIO to update tracked size
    fn resized(&mut self, size: UVec2);

    /// Called by GameIO to notify the window to display a virtual keyboard
    fn set_accepting_text_input(&mut self, accept: bool);

    /// Relative to the render. Top left is (-1.0, 1.0), bottom right is (1.0, -1.0)
    fn set_ime_cursor_area(&mut self, area: Rect);
}

pub enum GameWindowSurface {
    SurfaceTexture(wgpu::CurrentSurfaceTexture),
    RenderTarget(RenderTarget),
    None,
}
