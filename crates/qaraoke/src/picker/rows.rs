//! What the lists of the app have in common: a selection that is always in sight, and their rows.

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, ElementId, PathBuilder, Pixels, Rgba,
    ScrollStrategy, Stateful, UniformListScrollHandle, Window, canvas, div, point, prelude::*,
    relative, uniform_list,
};

use crate::{theme, words};

/// The selected place of a list.
#[derive(Default)]
pub struct Selection {
    place: usize,
    /// From this place on, each place has a second row with a line of its own. All rows are as high as each
    /// other, because the list on the screen needs that.
    lines_from: Option<usize>,
    scroll: UniformListScrollHandle,
}

/// One row of the list on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The first row of a place, and the only one of most.
    Row,
    /// The line below it.
    Line,
}

impl Selection {
    pub fn place(&self) -> usize {
        self.place
    }

    pub fn select(&mut self, place: usize) {
        self.place = place;
        self.show(place);
    }

    /// Brings a row into sight without selecting it.
    pub fn show(&self, place: usize) {
        let row = self.row_of(place);
        if self.has_line(place) {
            // With one row of room above it, both are in sight.
            let nearest = ScrollStrategy::Nearest;
            self.scroll.scroll_to_item_with_offset(row + 1, nearest, 1);
        } else {
            self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
        }
    }

    pub fn set_lines_from(&mut self, place: usize) {
        self.lines_from = Some(place);
    }

    fn has_line(&self, place: usize) -> bool {
        self.lines_from.is_some_and(|from| place >= from)
    }

    /// The first row of a place.
    fn row_of(&self, place: usize) -> usize {
        place + self.lines_from.map_or(0, |from| place.saturating_sub(from))
    }

    /// Moves by some places, down when positive, and stops at both ends of a list this long.
    pub fn move_by(&mut self, by: isize, length: usize) {
        self.select(self.place.saturating_add_signed(by).min(last(length)));
    }

    /// The list is another one now. The selection goes with its row, or stays where it is when that
    /// row is gone. It does not scroll when nothing moved, because someone may be looking around.
    pub fn follow(&mut self, row: Option<usize>, length: usize) {
        let place = row.unwrap_or(self.place.min(last(length)));
        if place != self.place {
            self.select(place);
        }
    }

    /// The list on the screen. Only the rows in sight are made, however long it is.
    pub fn render<V: 'static>(
        &self,
        name: &'static str,
        length: usize,
        cx: &Context<V>,
        row: impl Fn(&V, usize, &Context<V>) -> Stateful<Div> + 'static,
    ) -> AnyElement {
        self.render_parts(name, length, cx, move |this, place, _, cx| {
            row(this, place, cx)
        })
    }

    /// The same for a list with places that have a line below them.
    pub fn render_parts<V: 'static>(
        &self,
        name: &'static str,
        length: usize,
        cx: &Context<V>,
        row: impl Fn(&V, usize, Part, &Context<V>) -> Stateful<Div> + 'static,
    ) -> AnyElement {
        let lines_from = self.lines_from;
        let rows = cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .map(|number| {
                    let (place, part) = part_at(number, lines_from);
                    row(this, place, part, cx).debug_selector(|| match part {
                        Part::Row => format!("{name} {place}"),
                        Part::Line => format!("{name} {place} line"),
                    })
                })
                .collect::<Vec<_>>()
        });
        uniform_list(name, self.row_of(length), rows)
            .track_scroll(&self.scroll)
            .size_full()
            .into_any_element()
    }
}

/// What is in a row of the screen.
fn part_at(row: usize, lines_from: Option<usize>) -> (usize, Part) {
    match lines_from {
        Some(from) if row >= from => {
            let after = row - from;
            let part = [Part::Row, Part::Line][after % 2];
            (from + after / 2, part)
        }
        _ => (row, Part::Row),
    }
}

fn last(length: usize) -> usize {
    length.saturating_sub(1)
}

/// How a row stands out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// The keys act on it.
    Selected,
    /// Its list is not the one that has the keys, and comes back to it.
    Marked,
    Plain,
}

impl Look {
    pub fn new(is_selected: bool, has_keys: bool) -> Self {
        match (is_selected, has_keys) {
            (true, true) => Self::Selected,
            (true, false) => Self::Marked,
            (false, _) => Self::Plain,
        }
    }

    /// The colour of a text that has another one on a plain row.
    pub fn color(self, plain: Rgba, cx: &App) -> Rgba {
        match self {
            Self::Selected => theme::background(cx),
            Self::Marked | Self::Plain => plain,
        }
    }
}

/// An empty row. One click selects it, and the second one of a double click does more.
pub fn row<V: 'static>(
    place: usize,
    look: Look,
    text_size: Pixels,
    cx: &Context<V>,
    click: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
    double_click: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    row_with_id(place, place, look, text_size, cx, click, double_click)
}

/// The row below that one. It is a part of the same place.
pub fn line_row<V: 'static>(
    place: usize,
    look: Look,
    text_size: Pixels,
    cx: &Context<V>,
    click: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
    double_click: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let id = ("line", place);
    row_with_id(id, place, look, text_size, cx, click, double_click)
}

fn row_with_id<V: 'static>(
    id: impl Into<ElementId>,
    place: usize,
    look: Look,
    text_size: Pixels,
    cx: &Context<V>,
    click: impl Fn(&mut V, usize, &mut Context<V>) + 'static,
    double_click: impl Fn(&mut V, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .flex()
        .gap(text_size)
        .px(text_size)
        .py(text_size / 4.)
        .when(look == Look::Selected, |row| row.bg(theme::accent(cx)))
        .when(look == Look::Marked, |row| row.bg(theme::surface(cx)))
        .on_click(cx.listener(move |this: &mut V, event: &ClickEvent, _, cx| {
            // The rows can move between two clicks. The second one is for the row that the first one
            // selected, which may be somewhere else by now.
            if event.click_count() == 2 {
                double_click(this, cx);
            } else {
                click(this, place, cx);
            }
        }))
}

/// The wide text at the start of a row.
pub fn wide(text: String, color: Rgba) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_color(color)
        .child(text)
}

/// The text behind it, as wide as this part of the row.
pub fn narrow(text: String, part: f32, color: Rgba) -> Div {
    div()
        .flex_none()
        .w(relative(part))
        .truncate()
        .text_color(color)
        .child(text)
}

/// The place at the end of a row for the star of a favourite. It is a shape, because the font has no star.
pub fn star(text_size: Pixels, color: Option<Rgba>) -> Div {
    let shape = color.map(|color| {
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let radius = bounds.size.width / 2.;
                let mut shape = PathBuilder::fill();
                for corner in 0..10 {
                    // The first one is at the top, and every second one is closer to the middle.
                    let (sin, cos) = (std::f32::consts::PI / 5. * corner as f32).sin_cos();
                    let far = if corner % 2 == 0 {
                        radius
                    } else {
                        radius * 0.4
                    };
                    let to = bounds.center() + point(far * sin, far * -cos);
                    match corner {
                        0 => shape.move_to(to),
                        _ => shape.line_to(to),
                    }
                }
                shape.close();
                if let Ok(shape) = shape.build() {
                    window.paint_path(shape, color);
                }
            },
        )
        .size_full()
    });
    div()
        .flex_none()
        .self_center()
        .size(text_size * 0.8)
        .children(shape)
}

/// Says that the app listens: a dot, and a word where `room` is wide enough for both.
pub fn listening(text_size: Pixels, room: Pixels, window: &Window, cx: &App) -> Div {
    let (dot, gap) = (text_size * 0.5, text_size * 0.35);
    let word = words::LISTENING.get(cx);
    let has_room = dot + gap + theme::width(word, text_size, window, cx) <= room;
    let word = has_room.then(|| {
        div()
            .debug_selector(|| "listening word".to_owned())
            .child(word)
    });
    div()
        .flex()
        .items_center()
        .gap(gap)
        .h(text_size * theme::LINE_HEIGHT)
        .whitespace_nowrap()
        .font(theme::text_font(cx))
        .text_size(text_size)
        .line_height(relative(theme::LINE_HEIGHT))
        .text_color(theme::text(cx))
        .debug_selector(|| "listening".to_owned())
        .child(
            div()
                .debug_selector(|| "listening dot".to_owned())
                .flex_none()
                .size(dot)
                .rounded_full()
                .bg(theme::accent(cx)),
        )
        .children(word)
}

/// The row of keys at the bottom of a screen. When they are too many for one line, they take two.
pub fn hints(text_size: Pixels) -> Div {
    div().flex().flex_wrap().gap_x(text_size)
}

/// A key and what it does.
pub fn hint(key: &'static str, does: &'static str, cx: &App) -> impl IntoElement + use<> {
    hint_in(key, does, theme::muted(cx))
}

/// The same with another colour for what it does.
pub fn hint_in(key: &'static str, does: &'static str, color: Rgba) -> impl IntoElement + use<> {
    div()
        .debug_selector(|| format!("hint {key}"))
        .flex()
        .flex_none()
        .gap_2()
        .child(key)
        .child(div().text_color(color).child(does))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_with_a_line_has_two_rows() {
        let mut selection = Selection::default();
        assert_eq!([0, 1, 5].map(|place| selection.row_of(place)), [0, 1, 5]);
        selection.set_lines_from(2);
        assert_eq!(
            [0, 1, 2, 3, 4].map(|p| selection.row_of(p)),
            [0, 1, 2, 4, 6]
        );
        assert_eq!([1, 2].map(|place| selection.has_line(place)), [false, true]);
        for place in 0..5 {
            let row = selection.row_of(place);
            assert_eq!(part_at(row, Some(2)), (place, Part::Row));
            if place >= 2 {
                assert_eq!(part_at(row + 1, Some(2)), (place, Part::Line));
            }
        }
        assert_eq!(part_at(7, None), (7, Part::Row));
    }
}
