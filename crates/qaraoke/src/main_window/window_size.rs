//! The size that the window gets back after full screen.

use gpui::{App, Pixels, Size, Window};

/// On Wayland some desktops, such as Weston, leave this size to the app, and GPUI then keeps the one of the display.
pub(super) struct WindowSize {
    /// The other systems give the old size back by themselves.
    pub(super) can_be_ours: bool,
    normal: Size<Pixels>,
    /// The size in full screen, until the window has left it.
    full: Option<Size<Pixels>>,
}

impl WindowSize {
    pub(super) fn new(window: &Window, cx: &App) -> Self {
        Self {
            can_be_ours: cx.compositor_name() == "Wayland",
            normal: window.viewport_size(),
            full: None,
        }
    }

    /// Has to hear of each change of the window. Gives the size that the window has to get, when nobody else sets it.
    pub(super) fn follow(&mut self, window: &Window) -> Option<Size<Pixels>> {
        let size = window.viewport_size();
        if window.is_fullscreen() {
            self.full = Some(size);
            return None;
        }
        let is_still_full = self.full.take() == Some(size);
        if window.is_maximized() {
            return None;
        }
        if self.can_be_ours && is_still_full {
            return Some(self.normal);
        }
        self.normal = size;
        None
    }
}
