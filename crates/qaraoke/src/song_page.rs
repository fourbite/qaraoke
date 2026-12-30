//! The screen for what is seldom changed about the song that is on: its encoding, and the channel of
//! its guide melody. The song goes on behind it.

use gpui::{
    App, Context, Entity, Pixels, Render, Size, Subscription, Window, div, prelude::*, relative,
};
use qaraoke_library::SongSettings;
use qaraoke_song::Channel;

use crate::{
    countdown,
    host::{Host, HostEvent},
    picker::rows::{Look, Selection, hint, hints, narrow, row, wide},
    player::{Player, SongOn},
    reader::ENCODINGS,
    theme, title_bar,
    words::{self, Text},
};

pub struct SongPage {
    host: Entity<Host>,
    player: Entity<Player>,
    selected: Selection,
    /// The encoding that was chosen last does not fit the song.
    has_failed: bool,
    _subscriptions: [Subscription; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Encoding(Option<&'static str>),
    Guide(Option<Channel>),
}

impl Choice {
    /// The encodings come first, so that they are there without moving the list.
    fn all(song: &SongOn) -> impl Iterator<Item = Self> {
        let encodings = std::iter::once(None).chain(ENCODINGS.map(Some));
        let channels = song.melody.channels.iter().copied().map(Some);
        let channels = std::iter::once(None).chain(channels);
        encodings
            .map(Self::Encoding)
            .chain(channels.map(Self::Guide))
    }

    fn is_in_use(self, settings: &SongSettings) -> bool {
        match self {
            Self::Encoding(encoding) => settings.encoding.as_deref() == encoding,
            Self::Guide(channel) => settings.guide_channel == channel.map(Channel::number),
        }
    }

    fn text(self, song: &SongOn) -> Text<String> {
        match self {
            Self::Encoding(encoding) => words::encoding(encoding).into(),
            Self::Guide(None) => words::guessed_channel(song.melody.guess),
            Self::Guide(Some(channel)) => words::channel(channel),
        }
    }

    /// What it is about, on the first row of its kind.
    fn heading(self) -> Option<Text> {
        match self {
            Self::Encoding(None) => Some(words::ENCODING),
            Self::Guide(None) => Some(words::GUIDE),
            _ => None,
        }
    }
}

impl SongPage {
    pub fn new(host: Entity<Host>, player: Entity<Player>, cx: &mut Context<Self>) -> Self {
        let subscriptions = [
            cx.observe(&host, |_, _, cx| cx.notify()),
            cx.observe(&player, |_, _, cx| cx.notify()),
            cx.subscribe(&host, |this, _, event, cx| {
                if let HostEvent::WordsNotRead = event {
                    this.has_failed = true;
                    cx.notify();
                }
            }),
        ];
        Self {
            host,
            player,
            selected: Selection::default(),
            has_failed: false,
            _subscriptions: subscriptions,
        }
    }

    fn choices(&self, cx: &App) -> Vec<Choice> {
        let song = self.player.read(cx).song();
        song.into_iter().flat_map(Choice::all).collect()
    }

    /// Moves the selection by some places, down when positive, and stops at both ends.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        self.selected.move_by(by, self.choices(cx).len());
        cx.notify();
    }

    /// Uses the selected choice, now and the next time the song is sung.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        self.has_failed = false;
        let choice = self.choices(cx).get(self.selected.place()).copied();
        self.host.update(cx, |host, cx| match choice {
            Some(Choice::Encoding(encoding)) => host.choose_encoding(encoding, cx),
            Some(Choice::Guide(channel)) => {
                let channel = channel.map(Channel::number);
                host.change_song(|settings| settings.guide_channel = channel, cx);
            }
            None => {}
        });
        cx.notify();
    }
}

impl Render for SongPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_size = theme::text_size(title_bar::room(window));
        let length = self.choices(cx).len();
        let row =
            move |this: &Self, place, cx: &Context<Self>| this.choice_row(place, text_size, cx);
        let list = self.selected.render("choice", length, cx, row);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .children(self.render_words(title_bar::room(window), cx))
            .child(div().flex_1().min_h_0().py(text_size / 2.).child(list))
            .child(self.render_foot(text_size, cx))
    }
}

impl SongPage {
    /// The first words of the song, which show whether the encoding is right.
    fn render_words(&self, window: Size<Pixels>, cx: &App) -> Option<impl IntoElement + use<>> {
        let text_size = theme::text_size(window);
        let song = self.player.read(cx).song()?;
        let words = song.lyrics.first().map(|line| line.text().to_owned());
        Some(
            div()
                .flex_none()
                .debug_selector(|| "words".to_owned())
                .p(text_size)
                .pr(countdown::corner(window))
                .bg(theme::surface(cx))
                .child(
                    div()
                        .truncate()
                        .text_color(theme::muted(cx))
                        .child(song.title.clone()),
                )
                .children(
                    words.map(|words| div().truncate().text_size(text_size * 1.5).child(words)),
                ),
        )
    }

    fn choice_row(
        &self,
        place: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let look = Look::new(place == self.selected.place(), true);
        let click = |this: &mut Self, place, cx: &mut Context<Self>| {
            this.selected.select(place);
            cx.notify();
        };
        let row = row(place, look, text_size, cx, click, Self::choose);
        let Some((heading, text, is_in_use)) = self.describe(place, cx) else {
            return row;
        };
        let muted = look.color(theme::muted(cx), cx);
        row.child(narrow(heading.to_owned(), 0.25, muted))
            .child(wide(text, look.color(theme::text(cx), cx)))
            .when(is_in_use, |row| {
                row.child(narrow(words::IN_USE.get(cx).to_owned(), 0.25, muted))
            })
    }

    /// What the row in this place says, and whether its choice is in use.
    fn describe(&self, place: usize, cx: &App) -> Option<(&'static str, String, bool)> {
        let song = self.player.read(cx).song()?;
        let settings = self.host.read(cx).song_settings()?;
        let choice = Choice::all(song).nth(place)?;
        Some((
            choice.heading().map_or("", |heading| heading.get(cx)),
            choice.text(song).get(cx),
            choice.is_in_use(&settings),
        ))
    }

    fn render_foot(&self, text_size: Pixels, cx: &App) -> impl IntoElement + use<> {
        let settings = self.host.read(cx).song_settings();
        let trouble = self.player.read(cx).trouble().map(words::trouble);
        let guide = settings.map(|settings| words::guide(settings.has_guide_melody).get(cx));
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(
                trouble.map(|trouble| div().text_color(theme::danger(cx)).child(trouble.get(cx))),
            )
            .when(self.has_failed, |foot| {
                foot.child(
                    div()
                        .text_color(theme::danger(cx))
                        .child(words::NOT_READ.get(cx)),
                )
            })
            .child(
                hints(text_size)
                    .child(hint(words::ENTER_KEY, words::CHOOSE.get(cx), cx))
                    .child(hint(words::TAB_KEY, words::GUIDE_ON_OFF.get(cx), cx))
                    .child(hint(words::ESCAPE_KEY, words::TO_STAGE.get(cx), cx))
                    .children(guide.map(|guide| div().ml_auto().child(guide))),
            )
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl SongPage {
    /// Every choice, with a star before the ones in use.
    pub fn rows(&self, cx: &App) -> Vec<String> {
        let rows = (0..).map_while(|place| self.describe(place, cx));
        rows.map(|(_, text, is_in_use)| format!("{}{text}", if is_in_use { "* " } else { "" }))
            .collect()
    }

    /// What the rows are about, each on the first row of its kind.
    pub fn headings(&self, cx: &App) -> Vec<&'static str> {
        let rows = (0..).map_while(|place| self.describe(place, cx));
        rows.map(|(heading, ..)| heading).collect()
    }

    pub fn has_failed(&self) -> bool {
        self.has_failed
    }
}
