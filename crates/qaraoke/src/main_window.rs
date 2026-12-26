use gpui::{
    App, Bounds, Context, Render, Result, TitlebarOptions, Window, WindowAppearance, WindowBounds,
    WindowHandle, WindowOptions, div, prelude::*, px, relative, size,
};

use crate::{theme, words};

pub struct MainWindow;

pub fn open(cx: &mut App) -> Result<WindowHandle<MainWindow>> {
    todo!()
}

impl Render for MainWindow {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    fn app() -> TestAppContext {
        TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build()
    }

    #[test]
    fn opens_one_window_named_qaraoke() {
        let cx = app();
        let window = cx.update(open).expect("the window opens");

        assert_eq!(cx.windows().len(), 1);
        let title = VisualTestContext::from_window(window.into(), &cx).window_title();
        assert_eq!(title.as_deref(), Some("Qaraoke"));
    }

    /// Reads the drawn picture, because a window can open and still show nothing.
    #[test]
    fn shows_light_text_on_the_dark_background() {
        let mut cx = app();
        let window = cx.update(open).expect("the window opens");
        cx.run_until_parked();

        let image = cx.capture_screenshot(window.into()).expect("a picture");
        let (width, height) = (
            image.size().width.0 as usize,
            image.size().height.0 as usize,
        );
        let pixels = image.pixels();

        let edge = pixels[..width]
            .iter()
            .chain(&pixels[width * (height - 1)..]);
        assert!(edge.into_iter().all(|bgra| bgra[..3] == [0x12, 0x0B, 0x0B]));

        let text: Vec<usize> = (0..pixels.len())
            .filter(|&i| pixels[i][..3] == [0xFF, 0xF3, 0xF5])
            .collect();
        assert!(!text.is_empty(), "no text was drawn");
        let left = text.iter().map(|i| i % width).min().unwrap();
        let right = text.iter().map(|i| i % width).max().unwrap();
        assert!(
            (left + right).abs_diff(width) < width / 50,
            "text is off centre"
        );
    }
}
