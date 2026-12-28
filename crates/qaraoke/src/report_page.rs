//! The page for somebody who wants to tell what went wrong. It shows all that is sent, and leaves the sending to
//! them.

use std::sync::Arc;

use gpui::{
    App, Bounds, ClipboardItem, ClipboardKind, Context, Pixels, Render, Task, Window, canvas, div,
    fill, point, prelude::*, px, relative, rgb, size,
};
use qrcodegen::QrCode;

use crate::{
    countdown,
    language::Language,
    picker::rows::{Look, Selection, hint, hints, narrow, row, wide},
    report::{ADDRESS, HELP, KNOWN_PROBLEMS, Report, qr_code},
    theme,
    words::{self, Text},
};

/// Gives what there is to report. It reads files.
pub type FindReport = Arc<dyn Fn() -> Report + Send + Sync>;

/// The free squares around a QR code, without which a phone does not find it.
const EDGE: i32 = 4;

pub struct ReportPage {
    /// Not there for the moment in which the files are read.
    report: Option<Report>,
    selected: Selection,
    /// The report is on the clipboard.
    has_copied: bool,
    _look: Task<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Email,
    Form,
    Copy,
    KnownProblems,
    Help,
}

const CHOICES: [Choice; 5] = [
    Choice::Email,
    Choice::Form,
    Choice::Copy,
    Choice::KnownProblems,
    Choice::Help,
];

impl ReportPage {
    pub fn new(find_report: FindReport, cx: &mut Context<Self>) -> Self {
        let look = cx.spawn(async move |this, cx| {
            let report = cx.background_spawn(async move { find_report() }).await;
            let _ = this.update(cx, |this, cx| {
                this.report = Some(report);
                cx.notify();
            });
        });
        Self {
            report: None,
            selected: Selection::default(),
            has_copied: false,
            _look: look,
        }
    }

    fn selected_choice(&self) -> Choice {
        CHOICES[self.selected.place()]
    }

    /// Moves the selection by some places, down when positive, and stops at both ends.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        self.has_copied = false;
        self.selected.move_by(by, CHOICES.len());
        cx.notify();
    }

    /// Does what the selected row is for.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        let language = Language::current(cx);
        match (self.selected_choice(), &self.report) {
            (Choice::KnownProblems, _) => cx.open_url(KNOWN_PROBLEMS),
            (Choice::Help, _) => cx.open_url(HELP),
            (Choice::Email, Some(report)) => cx.open_url(&report.email(language)),
            (Choice::Form, Some(report)) => cx.open_url(&report.form()),
            (Choice::Copy, Some(report)) => {
                let text = ClipboardItem::new_string(report.text(language));
                cx.write_clipboard(ClipboardKind::Standard, text);
                self.has_copied = true;
            }
            (_, None) => {}
        }
        cx.notify();
    }

    fn describe(&self, choice: Choice) -> (Text, Text) {
        match choice {
            Choice::Email => (words::SEND_EMAIL, words::OPENS_MAIL),
            Choice::Form => (words::SEND_FORM, words::NEEDS_ACCOUNT),
            Choice::Copy if self.has_copied => (words::COPY_REPORT, words::COPIED),
            Choice::Copy => (words::COPY_REPORT, words::NO_STATUS),
            Choice::KnownProblems => (words::KNOWN_PROBLEMS, words::OPENS_BROWSER),
            Choice::Help => (words::GET_HELP, words::OPENS_BROWSER),
        }
    }
}

impl Render for ReportPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_size = theme::text_size(window.viewport_size());
        let corner = countdown::corner(window.viewport_size());
        let row =
            move |this: &Self, place, cx: &Context<Self>| this.choice_row(place, text_size, cx);
        let list = self.selected.render("way", CHOICES.len(), cx, row);
        let head = div()
            .flex_none()
            .p(text_size)
            .pr(corner)
            .bg(theme::surface(cx))
            .child(words::REPORT.get(cx));
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font_family(theme::FONT)
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(head)
            .child(self.render_report(text_size, window.scale_factor(), cx))
            .child(div().flex_1().min_h_0().child(list))
            .child(
                hints(text_size)
                    .flex_none()
                    .px(text_size)
                    .py(text_size / 2.)
                    .child(hint(words::ENTER_KEY, words::CHOOSE.get(cx), cx))
                    .child(hint(words::ESCAPE_KEY, words::BACK.get(cx), cx)),
            )
    }
}

impl ReportPage {
    /// The whole report on the left, and the same email for a phone on the right.
    fn render_report(&self, text_size: Pixels, scale: f32, cx: &App) -> gpui::Div {
        let place = div()
            .flex_none()
            .flex()
            .gap(text_size)
            .px(text_size)
            .py(text_size / 2.);
        let Some(report) = &self.report else {
            return place;
        };
        let language = Language::current(cx);
        let muted = |text: String| div().text_color(theme::muted(cx)).child(text);
        let text = report.text(language);
        let lines = text.lines().map(|line| {
            // An empty one has no height by itself.
            div()
                .min_h(text_size * theme::LINE_HEIGHT)
                .child(line.to_owned())
        });
        let left = div()
            .debug_selector(|| "report".to_owned())
            .flex_1()
            .min_w_0()
            .child(muted(words::YOU_SEND.get(cx).to_owned()))
            .child(ADDRESS)
            .child(report.subject())
            .child(
                div()
                    .mt(text_size / 2.)
                    .px(text_size / 2.)
                    .bg(theme::surface(cx))
                    .children(lines),
            );
        let code = qr_code(&report.email(language));
        place.child(left).children(code.map(|code| {
            div()
                .flex_none()
                .flex()
                .flex_col()
                .items_center()
                .child(render_code(code, text_size, scale))
                .child(muted(words::SCAN.get(cx).to_owned()))
        }))
    }

    fn choice_row(
        &self,
        place: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let look = Look::new(place == self.selected.place(), true);
        let click = |this: &mut Self, place, cx: &mut Context<Self>| {
            this.has_copied = false;
            this.selected.select(place);
            cx.notify();
        };
        let (text, status) = self.describe(CHOICES[place]);
        row(place, look, text_size, cx, click, Self::choose)
            .child(wide(
                text.get(cx).to_owned(),
                look.color(theme::text(cx), cx),
            ))
            .child(narrow(
                status.get(cx).to_owned(),
                0.4,
                look.color(theme::muted(cx), cx),
            ))
    }
}

/// Dark on white, which every phone reads. Each square is a whole number of dots of the screen, so that all have
/// the same size.
fn render_code(code: QrCode, text_size: Pixels, scale: f32) -> impl IntoElement {
    let squares = code.size() + 2 * EDGE;
    let dots = (text_size * 11.5 / px(1.) * scale / squares as f32).floor();
    let square = px(dots.max(1.) / scale);
    let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
        window.paint_quad(fill(bounds, rgb(0xFFFFFF)));
        for y in 0..code.size() {
            for x in (0..code.size()).filter(|x| code.get_module(*x, y)) {
                let place = point(square * (x + EDGE) as f32, square * (y + EDGE) as f32);
                let square = Bounds::new(bounds.origin + place, size(square, square));
                window.paint_quad(fill(square, rgb(0x000000)));
            }
        }
    };
    div()
        .debug_selector(|| "code".to_owned())
        .size(square * squares as f32)
        .child(canvas(|_, _, _| (), paint).size_full())
}

/// What the tests of the window look at.
#[cfg(test)]
impl ReportPage {
    pub fn report(&self) -> Option<&Report> {
        self.report.as_ref()
    }

    pub fn has_copied(&self) -> bool {
        self.has_copied
    }
}
