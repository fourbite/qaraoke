//! Draws off screen, on the graphics card of the computer.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use gpui::{
    AppContext, BgraImage, PlatformHeadlessRenderer, Scene, TestAppContext, WindowHandle, px, size,
};
use qaraoke::theme;

use super::show::Show;

/// One at a time, as decision 8 says.
static TURN: Mutex<()> = Mutex::new(());

/// The time that the graphics card took for the last frame, where it says so.
static ON_CARD: Mutex<Option<Duration>> = Mutex::new(None);

pub struct Screen {
    cx: TestAppContext,
    window: WindowHandle<Show>,
    _turn: MutexGuard<'static, ()>,
}

impl Screen {
    /// `width` and `height` are the points of the screen.
    pub fn new(width: f32, height: f32, show: Show) -> Self {
        let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(|| {
                let renderer = gpui_platform::current_headless_renderer()?;
                Ok(renderer.map(|renderer| Box::new(Waiting(renderer)) as _))
            })
            .build();
        cx.update(|cx| theme::load_font(cx));
        // Off screen, two points of the screen are one unit of the window.
        let window = cx
            .open_headless_window(size(px(width / 2.), px(height / 2.)), |_, cx| {
                cx.new(|_| show)
            })
            .expect("there is a renderer");
        cx.run_until_parked_with_frame();
        Self {
            cx,
            window,
            _turn: turn,
        }
    }

    pub fn show<R>(&mut self, work: impl FnOnce(&mut Show) -> R) -> R {
        self.window
            .update(&mut self.cx, |show, _, _| work(show))
            .expect("the window is open")
    }

    /// Draws the frame of this moment, until the graphics card is done with it. Gives the time of the card alone.
    pub fn draw(&mut self, position: Duration) -> Option<Duration> {
        ON_CARD.lock().expect("nothing fails with it").take();
        self.window
            .update(&mut self.cx, |show, _, cx| {
                show.position = position;
                show.now = position;
                cx.notify();
            })
            .expect("the window is open");
        self.cx.run_until_parked_with_frame();
        *ON_CARD.lock().expect("nothing fails with it")
    }

    pub fn picture(&mut self) -> BgraImage {
        let picture = self.cx.capture_screenshot(self.window.into());
        picture.expect("the renderer gives the picture back")
    }
}

/// Waits for the graphics card after each frame, so that its work is in the time of the frame. A real window does not wait.
struct Waiting(Box<dyn PlatformHeadlessRenderer>);

impl PlatformHeadlessRenderer for Waiting {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: gpui::Size<gpui::DevicePixels>,
    ) -> gpui::Result<BgraImage> {
        self.0.render_scene_to_image(scene, size)
    }

    fn render_scene(
        &mut self,
        scene: &Scene,
        size: gpui::Size<gpui::DevicePixels>,
    ) -> gpui::Result<()> {
        self.0.render_scene(scene, size)?;
        #[cfg(feature = "measure")]
        if let Ok(stats) = self.0.take_gpu_stats() {
            *ON_CARD.lock().expect("nothing fails with it") = stats.frame_times.last().copied();
        }
        Ok(())
    }

    fn sprite_atlas(&self) -> std::rc::Rc<dyn gpui::PlatformAtlas> {
        self.0.sprite_atlas()
    }

    #[cfg(feature = "measure")]
    fn take_gpu_stats(&mut self) -> gpui::Result<gpui::GpuStats> {
        self.0.take_gpu_stats()
    }
}
