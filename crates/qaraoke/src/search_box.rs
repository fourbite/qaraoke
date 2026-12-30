//! A line of text that somebody types: the search, which takes what is typed on every screen of the app, and the
//! name of a singer.

mod line;

use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, ClipboardKind, Context, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Hsla, Pixels, Point, ShapedLine, TextAlign,
    TextRun, UTF16Selection, UnderlineStyle, Window, canvas, fill, point, prelude::*, px, size,
};

use crate::{theme, words::Text};
pub use line::Move;
use line::{Line, from_utf16};

pub struct SearchBox {
    line: Line,
    focus: FocusHandle,
    /// What it says while it is empty.
    hint: Text,
    /// Another box takes what is typed.
    is_resting: bool,
    /// The text as it was drawn last and how far it was moved, for the window of an input method.
    drawn: Option<(ShapedLine, Pixels)>,
}

/// The text is another one now.
pub struct Edited;

impl EventEmitter<Edited> for SearchBox {}

impl SearchBox {
    pub fn new(focus: FocusHandle, hint: Text) -> Self {
        Self {
            line: Line::default(),
            focus,
            hint,
            is_resting: false,
            drawn: None,
        }
    }

    /// Another one that takes the place of this one while this one rests. Its text goes when somebody types.
    pub fn another(&self, hint: Text, text: &str) -> Self {
        let mut other = Self::new(self.focus.clone(), hint);
        other.line.insert(text);
        other.line.select_all();
        other
    }

    /// Another one with a text to correct, and room for this many bytes. The cursor is at the end.
    pub fn with_text(&self, hint: Text, text: &str, room: usize) -> Self {
        let mut other = Self::new(self.focus.clone(), hint);
        other.line = Line::with_room(room);
        other.line.insert(text);
        other
    }

    /// Whether it leaves what is typed to another one, and has no cursor.
    pub fn rest(&mut self, is_resting: bool, cx: &mut Context<Self>) {
        self.is_resting = is_resting;
        cx.notify();
    }

    pub fn text(&self) -> &str {
        self.line.text()
    }

    /// Whether somebody is in the middle of a search. A text that the next letter replaces is left from
    /// the last one.
    pub fn is_searching(&self) -> bool {
        self.line.selection() != (0..self.text().len())
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, |line| {
            line.select_all();
            line.insert("");
        });
    }

    /// The next text that is typed takes the place of all of it.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, Line::select_all);
    }

    pub fn go(&mut self, to: Move, selects: bool, cx: &mut Context<Self>) {
        self.edit(cx, |line| line.go(to, selects));
    }

    pub fn delete_back(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, Line::delete_back);
    }

    pub fn delete_forward(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, Line::delete_forward);
    }

    pub fn copy(&self, cx: &mut Context<Self>) {
        let selection = self.line.selection();
        if !selection.is_empty() {
            let text = self.line.text()[selection].to_owned();
            cx.write_clipboard(ClipboardKind::Standard, ClipboardItem::new_string(text));
        }
    }

    pub fn cut(&mut self, cx: &mut Context<Self>) {
        if !self.line.selection().is_empty() {
            self.copy(cx);
            self.delete_back(cx);
        }
    }

    pub fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx
            .read_clipboard(ClipboardKind::Standard)
            .and_then(|item| item.text())
        {
            self.edit(cx, |line| line.insert(&text));
        }
    }

    fn edit<T>(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut Line) -> T) -> T {
        let before = self.line.text().to_owned();
        let result = edit(&mut self.line);
        if self.line.text() != before {
            cx.emit(Edited);
        }
        cx.notify();
        result
    }
}

/// Gives the search box what is typed, without showing it.
pub fn take_typing(search: &Entity<SearchBox>) -> impl IntoElement + use<> {
    let search = search.clone();
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| take_input(bounds, &search, window, cx),
    )
    .absolute()
    .size_full()
}

fn take_input(
    bounds: Bounds<Pixels>,
    search: &Entity<SearchBox>,
    window: &mut Window,
    cx: &mut App,
) {
    let focus = search.read(cx).focus.clone();
    let handler = ElementInputHandler::new(bounds, search.clone());
    window.handle_input(&focus, handler, cx);
}

impl Render for SearchBox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_size = window.text_style().font_size.to_pixels(window.rem_size());
        let shaped = self.shape(text_size, window, cx);
        let (cursor, selection) = (self.line.cursor(), self.line.selection());
        let is_empty = self.line.text().is_empty();
        let is_resting = self.is_resting;
        let search = cx.entity();
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                if !is_resting {
                    take_input(bounds, &search, window, cx);
                }
                let x = |at| {
                    if is_empty {
                        px(0.)
                    } else {
                        shaped.x_for_index(at)
                    }
                };
                let cursor_width = (text_size / 12.).max(px(2.));
                // A long text moves left, so that the cursor is always there to see.
                let left = (bounds.size.width - cursor_width - x(cursor)).min(px(0.));
                let origin = bounds.origin + point(left, px(0.));
                let mark = |from, width, color: Hsla| {
                    let at = origin + point(from, px(0.));
                    fill(Bounds::new(at, size(width, bounds.size.height)), color)
                };
                let selected = x(selection.end) - x(selection.start);
                let accent = Hsla::from(theme::accent(cx));
                if !is_resting {
                    window.paint_quad(mark(
                        x(selection.start),
                        selected,
                        accent.opacity(theme::SELECTED),
                    ));
                }
                // The hint starts behind the cursor, which would cover its first letter.
                let hint = if is_empty { cursor_width * 2. } else { px(0.) };
                // A letter that the system cannot draw must not end the app.
                let _ = shaped.paint(
                    origin + point(hint, px(0.)),
                    bounds.size.height,
                    TextAlign::Left,
                    None,
                    window,
                    cx,
                );
                if !is_resting {
                    window.paint_quad(mark(x(cursor), cursor_width, accent));
                }
                search.update(cx, |search, _| search.drawn = Some((shaped, left)));
            },
        )
        .w_full()
        .h(text_size * theme::LINE_HEIGHT)
    }
}

impl SearchBox {
    fn shape(&self, text_size: Pixels, window: &Window, cx: &App) -> ShapedLine {
        let run = |len, color: Hsla, is_composing: bool| TextRun {
            len,
            font: theme::text_font(cx),
            color,
            background_color: None,
            underline: is_composing.then(|| UnderlineStyle {
                thickness: px(2.),
                color: Some(color),
                wavy: false,
            }),
            strikethrough: None,
        };
        let text = self.line.text();
        let (text, runs) = if text.is_empty() {
            let text = self.hint.get(cx);
            let run = run(text.len(), theme::muted(cx).into(), false);
            (text.to_owned(), vec![run])
        } else {
            let composing = self.line.composing().unwrap_or_default();
            let color = theme::text(cx).into();
            let runs = vec![
                run(composing.start, color, false),
                run(composing.len(), color, true),
                run(text.len() - composing.end, color, false),
            ];
            (text.to_owned(), runs)
        };
        window
            .text_system()
            .shape_line(text.into(), text_size, &runs, None)
    }
}

impl EntityInputHandler for SearchBox {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.line.in_utf8(&range);
        *adjusted = Some(self.line.to_utf16(&range));
        Some(self.line.text()[range].to_owned())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.line.to_utf16(&self.line.selection()),
            reversed: self.line.is_reversed(),
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        let composing = self.line.composing()?;
        Some(self.line.to_utf16(&composing))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.edit(cx, Line::stop_composing);
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(cx, |line| match range {
            Some(range) => {
                line.replace(line.in_utf8(&range), text);
            }
            None => line.insert(text),
        });
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.edit(cx, |line| {
            let range = range.map(|range| line.in_utf8(&range));
            let new = line.compose(range, text);
            // The selection is given inside the new text.
            if let Some(selected) = selected {
                let selected = from_utf16(&line.text()[new.clone()], &selected);
                line.select(new.start + selected.start..new.start + selected.end);
            }
        });
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let (drawn, left) = self.drawn.as_ref()?;
        let range = self.line.in_utf8(&range);
        let x = |at| bounds.left() + *left + drawn.x_for_index(at);
        Some(Bounds::from_corners(
            point(x(range.start), bounds.top()),
            point(x(range.end), bounds.bottom()),
        ))
    }

    fn character_index_for_point(
        &mut self,
        _: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}
