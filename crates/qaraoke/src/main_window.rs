use gpui::{
    App, Bounds, Context, Entity, Render, Result, Task, TitlebarOptions, Window, WindowAppearance,
    WindowBounds, WindowHandle, WindowOptions, div, prelude::*, px, relative, size,
};

use crate::{theme, words};

pub struct MainWindow;

/// Opens the app's window with `root` in it.
pub fn open<V: Render>(
    cx: &mut App,
    root: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Result<WindowHandle<V>>> {
    theme::load_font(cx);
    // The title bar follows the system otherwise, and is white above a dark screen.
    cx.set_window_appearance(Some(WindowAppearance::Dark));

    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(960.), px(600.))),
        titlebar: Some(TitlebarOptions {
            title: Some(words::APP_NAME.into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    cx.open_window(options, root)
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::background())
            .text_color(theme::text())
            .font_family(theme::FONT)
            .text_size(window.viewport_size().height * 0.12)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(words::APP_NAME)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AnyWindowHandle, TestAppContext, VisualTestContext};

    use super::*;

    fn opened() -> (TestAppContext, AnyWindowHandle) {
        let cx = TestAppContext::builder()
            .with_text_system(gpui_platform::current_text_system())
            .with_renderer_factory(gpui_platform::current_headless_renderer)
            .build();
        cx.update(|cx| open(cx, |_, cx| cx.new(|_| MainWindow)))
            .detach();
        cx.run_until_parked();
        let windows = cx.windows();
        assert_eq!(windows.len(), 1);
        (cx, windows[0])
    }

    #[test]
    fn opens_one_window_named_qaraoke() {
        let (cx, window) = opened();

        let title = VisualTestContext::from_window(window, &cx).window_title();
        assert_eq!(title.as_deref(), Some("Qaraoke"));
    }

    /// Reads the drawn picture, because a window can open and still show nothing.
    #[test]
    fn shows_light_text_on_the_dark_background() {
        let (mut cx, window) = opened();

        let image = cx.capture_screenshot(window).expect("a picture");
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
            "text is off centre: {left} to {right} of {width}"
        );
    }
}
