//! The title bar, where the system leaves it to the app: on GNOME with Wayland. The others draw one themselves.

use gpui::{
    AnyElement, App, CursorStyle, Decorations, Div, MouseButton, Pixels, ResizeEdge, SharedString,
    Size, Stateful, Window, div, prelude::*, px,
};

use crate::{theme, words};

const HEIGHT: Pixels = px(36.);

/// How close to an edge the mouse takes hold of it.
const GRIP: Pixels = px(6.);

/// Whether this window has the bar. A window that fills the display needs none.
fn is_here(window: &Window) -> bool {
    let is_ours = matches!(window.window_decorations(), Decorations::Client { .. });
    is_ours && !window.is_fullscreen()
}

/// The size that is left for the screens.
pub fn room(window: &Window) -> Size<Pixels> {
    let mut room = window.viewport_size();
    if is_here(window) {
        room.height -= HEIGHT;
    }
    room
}

/// Puts the bar above everything in the window.
pub fn above(content: Div, window: &Window, cx: &App) -> Div {
    if !is_here(window) {
        return content;
    }
    let grips = (!window.is_maximized()).then(grips);
    div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .child(bar(cx))
        .child(div().flex_1().min_h_0().child(content))
        .children(grips.into_iter().flatten())
}

fn bar(cx: &App) -> AnyElement {
    div()
        .id("title-bar")
        .debug_selector(|| "title-bar".to_owned())
        .flex_none()
        .h(HEIGHT)
        .flex()
        .items_center()
        .justify_between()
        .pl(px(16.))
        .bg(theme::surface(cx))
        .text_color(theme::muted(cx))
        .font(theme::text_font(cx))
        .text_size(px(14.))
        .on_mouse_down(MouseButton::Left, |event, window, _| {
            if event.click_count == 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
        .on_mouse_down(MouseButton::Right, |event, window, _| {
            window.show_window_menu(event.position);
        })
        .child(words::APP_NAME)
        .child(
            div()
                .flex()
                .h_full()
                .child(button("minimize", line(cx), cx).on_click(|_, window, _| {
                    window.minimize_window();
                }))
                .child(button("maximize", square(cx), cx).on_click(|_, window, _| {
                    window.zoom_window();
                }))
                .child(button("close", "×", cx).on_click(|_, window, _| {
                    window.remove_window();
                })),
        )
        .into_any_element()
}

/// Shapes, because the font has no letters for the first two.
fn line(cx: &App) -> Div {
    div().w(px(10.)).h(px(1.)).bg(theme::text(cx))
}

fn square(cx: &App) -> Div {
    div().size(px(10.)).border_1().border_color(theme::text(cx))
}

fn button(name: &'static str, sign: impl IntoElement, cx: &App) -> Stateful<Div> {
    let background = theme::background(cx);
    div()
        .id(SharedString::from(name))
        .debug_selector(|| name.to_owned())
        .w(px(44.))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(20.))
        .text_color(theme::text(cx))
        .hover(move |style| style.bg(background))
        // Or the bar would take it for the start of a move.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(sign)
}

/// What the mouse takes to make the window larger. The corners are last, so that they are on top.
fn grips() -> [Stateful<Div>; 8] {
    use ResizeEdge::*;

    [
        Top,
        Bottom,
        Left,
        Right,
        TopLeft,
        TopRight,
        BottomLeft,
        BottomRight,
    ]
    .map(|edge| {
        let grip = div()
            .id(SharedString::from(format!("{edge:?}")))
            .debug_selector(move || format!("{edge:?}"))
            .absolute()
            .cursor(cursor(edge))
            // untested: only a real window has a size to pull on
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.start_window_resize(edge);
                cx.stop_propagation();
            });
        let is_low = matches!(edge, Bottom | BottomLeft | BottomRight);
        let is_right = matches!(edge, Right | TopRight | BottomRight);
        let grip = grip.when_else(is_low, |grip| grip.bottom_0(), |grip| grip.top_0());
        let grip = grip.when_else(is_right, |grip| grip.right_0(), |grip| grip.left_0());
        match edge {
            Top | Bottom => grip.w_full().h(GRIP),
            Left | Right => grip.h_full().w(GRIP),
            _ => grip.size(GRIP * 2.),
        }
    })
}

fn cursor(edge: ResizeEdge) -> CursorStyle {
    use ResizeEdge::*;

    match edge {
        Top | Bottom => CursorStyle::ResizeUpDown,
        Left | Right => CursorStyle::ResizeLeftRight,
        TopLeft | BottomRight => CursorStyle::ResizeUpLeftDownRight,
        TopRight | BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_shows_which_way_an_edge_goes() {
        use ResizeEdge::*;

        for (edges, shown) in [
            ([Top, Bottom], CursorStyle::ResizeUpDown),
            ([Left, Right], CursorStyle::ResizeLeftRight),
            ([TopLeft, BottomRight], CursorStyle::ResizeUpLeftDownRight),
            ([TopRight, BottomLeft], CursorStyle::ResizeUpRightDownLeft),
        ] {
            assert_eq!(edges.map(cursor), [shown; 2]);
        }
    }
}
