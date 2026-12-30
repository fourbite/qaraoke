//! The page about the last night of singing, in the place of the stage, and the picture of it to share.

mod card;

use std::sync::Arc;

use gpui::{
    App, Context, Entity, ObjectFit, Pixels, Render, RenderImage, Subscription, Window, div, img,
    prelude::*, relative,
};

use crate::{
    ending,
    host::Host,
    picker::rows::{hint, hints},
    saving, theme, title_bar,
    words::{self, Text},
};
use card::Card;

pub struct Summary {
    host: Entity<Host>,
    /// The one that is drawn, so that it is drawn again only when it says something else.
    shown: Option<(Card, Arc<RenderImage>)>,
    /// Somebody chooses the place for the picture.
    is_asking: bool,
    /// Whether the last picture was saved.
    was_saved: Option<bool>,
    _changes: Subscription,
}

impl Summary {
    pub fn new(host: Entity<Host>, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe(&host, |_, _, cx| cx.notify()),
            host,
            shown: None,
            is_asking: false,
            was_saved: None,
        }
    }

    fn card(&self, cx: &App) -> Option<Card> {
        Card::new(self.host.read(cx), cx)
    }

    /// Asks where the picture goes, and puts it there. That goes on when the page is closed.
    pub fn save(&mut self, cx: &mut Context<Self>) {
        let Some(card) = self.card(cx).filter(|_| !self.is_asking) else {
            return;
        };
        let host = self.host.downgrade();
        (self.is_asking, self.was_saved) = (true, None);
        let name = format!("Qaraoke {}.png", card.day());
        let asked = cx.prompt_for_new_path(&saving::home_folder("Pictures"), Some(&name));
        cx.spawn(async move |this, cx| {
            let was_saved = match asked.await {
                Ok(Ok(Some(file))) => {
                    // Only now, because a name may be deleted while somebody chooses the place.
                    let drawing = host.read_with(cx, |host, cx| {
                        Some(Card::new(host, cx)?.draw(cx.svg_renderer()))
                    });
                    let working = cx.update(|cx| ending::begin(cx));
                    let saved = cx.background_spawn(async move {
                        let _working = working;
                        let png = drawing.ok().flatten().and_then(|drawing| drawing.png());
                        png.is_some_and(|png| {
                            saving::write(&saving::with_ending(file, "png"), &png).is_ok()
                        })
                    });
                    Some(saved.await)
                }
                // There was no way to ask.
                Ok(Err(_)) => Some(false),
                Ok(Ok(None)) | Err(_) => None,
            };
            let _ = this.update(cx, |this, cx| {
                (this.is_asking, this.was_saved) = (false, was_saved);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn drawn(&mut self, cx: &App) -> Option<Arc<RenderImage>> {
        let card = self.card(cx)?;
        if self.shown.as_ref().is_none_or(|(shown, _)| *shown != card) {
            let image = card.draw(cx.svg_renderer()).for_display()?;
            self.shown = Some((card, image));
        }
        self.shown.as_ref().map(|(_, image)| image.clone())
    }

    fn render_foot(&self, has_card: bool, text_size: Pixels, cx: &App) -> impl IntoElement + use<> {
        let said = self.was_saved.map(|was_saved| {
            let (text, color) = if was_saved {
                (words::PICTURE_SAVED, theme::text(cx))
            } else {
                (words::PICTURE_NOT_SAVED, theme::danger(cx))
            };
            div().ml_auto().text_color(color).child(text.get(cx))
        });
        let save = |save: Text| hint(words::ENTER_KEY, save.get(cx), cx);
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .child(
                hints(text_size)
                    .children(has_card.then(|| save(words::SAVE_PICTURE)))
                    .child(hint(words::ESCAPE_KEY, words::BACK.get(cx), cx))
                    // In the same line, so that the page keeps its size.
                    .children(said),
            )
    }
}

impl Render for Summary {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_size = theme::text_size(title_bar::room(window));
        let image = self.drawn(cx);
        let has_card = image.is_some();
        let page = div().flex_1().min_h_0().relative();
        let page = match image {
            Some(image) => page.child(
                img(image)
                    .debug_selector(|| "summary".to_owned())
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),
            None => page
                .flex()
                .items_center()
                .justify_center()
                .p(text_size)
                .text_color(theme::muted(cx))
                .child(words::NOTHING_SUNG.get(cx)),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(page)
            .child(self.render_foot(has_card, text_size, cx))
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl Summary {
    /// Every line of the page, or nothing when there was no song.
    pub fn texts(&self, cx: &App) -> Vec<String> {
        let card = self.card(cx);
        card.map_or(Vec::new(), |card| card.texts(&cx.svg_renderer()))
    }

    pub fn was_saved(&self) -> Option<bool> {
        self.was_saved
    }
}
