//! QR codes, for what somebody does on a phone.

use gpui::{Bounds, Pixels, Window, canvas, div, fill, point, prelude::*, px, rgb, size};
use qrcodegen::{QrCode, QrCodeEcc};

/// The free squares around a code, without which a phone does not find it.
const EDGE: i32 = 4;

/// A link as a QR code. Large squares are read from farther away than many spare ones.
pub fn code(link: &str) -> Option<QrCode> {
    QrCode::encode_text(link, QrCodeEcc::Low).ok()
}

/// Dark on white in every theme, which every phone reads, and not wider than `width`. Each square is a whole number
/// of dots of the screen, so that all have the same size.
pub fn render(code: QrCode, width: Pixels, scale: f32) -> impl IntoElement {
    let squares = code.size() + 2 * EDGE;
    let dots = (width / px(1.) * scale / squares as f32).floor();
    let square = px(dots.max(1.) / scale);
    let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, _: &mut gpui::App| {
        window.paint_quad(fill(bounds, rgb(0xFFFFFF)));
        // One that moves can be between two dots, and light would come through between the squares.
        let whole = |at: Pixels| px((at / px(1.) * scale).round() / scale);
        let origin = bounds.origin.map(whole);
        for y in 0..code.size() {
            for x in (0..code.size()).filter(|x| code.get_module(*x, y)) {
                let place = point(square * (x + EDGE) as f32, square * (y + EDGE) as f32);
                let square = Bounds::new(origin + place, size(square, square));
                window.paint_quad(fill(square, rgb(0x000000)));
            }
        }
    };
    div()
        .debug_selector(|| "code".to_owned())
        .flex_none()
        .size(square * squares as f32)
        .child(canvas(|_, _, _| (), paint).size_full())
}
