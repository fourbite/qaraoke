//! The score of a song, right after it. It takes the place of the break for a moment, or of the stage when no
//! song waits.

use std::time::Duration;

use gpui::{App, Context, Entity, Pixels, Render, WeakEntity, Window, div, prelude::*, relative};

use crate::{
    background,
    between_songs::Break,
    countdown::corner,
    host::Host,
    picker::rows::{hint, hints},
    theme, title_bar,
    words::{self, Text},
};

/// How long it is there.
pub const LENGTH: Duration = Duration::from_secs(5);

pub struct ScorePage {
    score: u8,
    host: Entity<Host>,
    /// It counts on behind this page.
    between_songs: Option<WeakEntity<Break>>,
}

impl ScorePage {
    pub fn new(
        score: u8,
        host: Entity<Host>,
        between_songs: Option<&Entity<Break>>,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Some(between_songs) = between_songs {
            cx.observe(between_songs, |_, _, cx| cx.notify()).detach();
        }
        Self {
            score,
            host,
            between_songs: between_songs.map(Entity::downgrade),
        }
    }

    /// Everything it says, from the top.
    fn texts(&self) -> (String, Text, Text, Text) {
        let sentence = words::about_score(self.score);
        (
            self.score.to_string(),
            sentence,
            words::EXPERIMENTAL,
            words::SCORE_DEPENDS,
        )
    }

    /// The next song, who sings it and when it starts, for whoever has to get the microphone.
    fn next(&self, cx: &App) -> Option<(String, bool)> {
        let between_songs = self.between_songs.as_ref()?.upgrade()?;
        let host = self.host.read(cx);
        let title = host.title(&host.next_song()?.path);
        let between_songs = between_songs.read(cx);
        let is_waiting = between_songs.is_waiting();
        let when = if is_waiting {
            String::new()
        } else {
            words::starts_in(between_songs.seconds_left()).get(cx)
        };
        let singer = host.next_singer().map(words::next_singer);
        let next = singer.unwrap_or(words::NEXT_SONG.into()).get(cx);
        Some((
            format!("{next} {title}  {when}").trim_end().to_owned(),
            is_waiting,
        ))
    }

    fn render_foot(&self, text_size: Pixels, cx: &App) -> gpui::Div {
        let keys = hints(text_size).justify_center();
        let foot = div().w_full().flex().flex_col().items_center();
        let Some((next, is_waiting)) = self.next(cx) else {
            return foot.child(keys.child(hint(words::ENTER_KEY, words::GO_ON.get(cx), cx)));
        };
        let (wait_key, wait) = Break::wait_hint(is_waiting);
        let next = div().max_w_full().line_clamp(1).child(next);
        foot.child(next.debug_selector(|| "next after score".to_owned()))
            .child(
                keys.child(hint(words::ENTER_KEY, words::START_NOW.get(cx), cx))
                    .child(hint(wait_key, wait.get(cx), cx)),
            )
    }
}

impl Render for ScorePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = title_bar::room(window);
        let text_size = theme::text_size(viewport);
        let (score, sentence, experimental, depends) = self.texts();
        let muted = |text: Text| {
            div()
                .max_w_full()
                .text_center()
                .text_color(theme::muted(cx))
                .child(text.get(cx))
        };
        background::behind(cx)
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(corner(viewport))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .text_color(theme::text(cx))
            .child(
                div()
                    .debug_selector(|| "score".to_owned())
                    .text_size(viewport.height * 0.25)
                    .line_height(relative(1.2))
                    .text_color(theme::accent(cx))
                    .child(score),
            )
            .child(
                div()
                    .debug_selector(|| "about score".to_owned())
                    .max_w_full()
                    .text_center()
                    .text_size(text_size * 2.)
                    .child(sentence.get(cx)),
            )
            .child(
                muted(experimental)
                    .debug_selector(|| "experimental".to_owned())
                    .mt(text_size),
            )
            .child(
                muted(depends)
                    .debug_selector(|| "score depends".to_owned())
                    .mb(text_size * 2.),
            )
            .child(self.render_foot(text_size, cx))
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl ScorePage {
    pub fn lines(&self, cx: &App) -> Vec<String> {
        let (score, sentence, experimental, depends) = self.texts();
        let lines = [sentence, experimental, depends].map(|text| text.get(cx).to_owned());
        let next = self.next(cx).map(|(next, _)| next);
        std::iter::once(score).chain(lines).chain(next).collect()
    }
}
