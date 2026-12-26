//! Colour tokens and type from `docs/design.md`.

use std::borrow::Cow;

use gpui::{App, Pixels, Rgba, Size, px, rgb};

/// The family name inside the bundled font file.
pub const FONT: &str = "Noto Sans Thai";

/// The bundled font file.
pub const FONT_FILE: &[u8] = include_bytes!("../assets/fonts/NotoSansThai-Regular.ttf");

/// Line height for one unit of text size. Thai stacks marks above and below.
pub const LINE_HEIGHT: f32 = 1.5;

/// Makes [`FONT`] available, so that every computer shows the same letters.
pub fn load_font(cx: &App) {
    cx.text_system()
        .add_fonts(vec![Cow::Borrowed(FONT_FILE)])
        .expect("the bundled font is a font");
}

/// The size of the text around the lyrics, for a window. It is read from as far away as they are.
pub fn text_size(window: Size<Pixels>) -> Pixels {
    (window.height * 0.032).max(px(18.))
}

pub fn background() -> Rgba {
    rgb(0x0B0B12)
}

pub fn surface() -> Rgba {
    rgb(0x171722)
}

pub fn text() -> Rgba {
    rgb(0xF5F3FF)
}

pub fn muted() -> Rgba {
    rgb(0xA3A0B8)
}

pub fn accent() -> Rgba {
    rgb(0xFFB224)
}

/// One for each burst in turn. None is close to `text`, which the greeting is written in.
pub fn fireworks() -> [Rgba; 4] {
    [accent(), rgb(0xFF6369), rgb(0x5CC8FF), rgb(0xB58CFF)]
}

pub fn danger() -> Rgba {
    rgb(0xFF6369)
}
