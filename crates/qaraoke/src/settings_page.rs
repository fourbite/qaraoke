//! The settings of the app: the sound, and the countdown to the new year. The song goes on behind them.

use std::{path::Path, time::Duration};

use gpui::{
    App, Context, Entity, PathPromptOptions, Pixels, Render, Subscription, Task, Window, div,
    prelude::*, relative,
};
use qaraoke_engine::OutputDevice;

use crate::{
    beat::Flash,
    countdown::{self, Countdown},
    displays::Displays,
    host::Host,
    language::Language,
    picker::rows::{Look, Selection, hint, hints, narrow, row, wide},
    player::{Player, PlayerEvent, Trouble},
    theme,
    words::{self, Text},
};

/// The setting that says whether the countdown to the new year is on, and its value when it is not.
pub const COUNTDOWN: &str = "countdown";
pub const OFF: &str = "off";

/// The setting with the language that somebody chose. Without one, the language is the one of the system.
pub const LANGUAGE: &str = "language";

/// How often the page looks which devices are connected.
const LOOK: Duration = Duration::from_secs(2);

/// For one press of a key, in percent.
const VOLUME_STEP: i8 = 5;

/// For one press of a key, in milliseconds. Nobody sees less.
const DELAY_STEP: i16 = 50;

pub struct SettingsPage {
    host: Entity<Host>,
    player: Entity<Player>,
    countdown: Entity<Countdown>,
    displays: Entity<Displays>,
    selected: Selection,
    devices: Vec<OutputDevice>,
    flash: Flash,
    /// The SoundFont that was chosen last does not work.
    has_failed: bool,
    /// The next Enter clears the history.
    asks_to_clear: bool,
    _looks: Task<()>,
    _subscriptions: [Subscription; 5],
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    /// The device with this id, or the one of the system.
    Speaker(Option<String>),
    Volume,
    LyricDelay,
    SoundFont,
    LyricsDisplay,
    Countdown,
    TryCountdown,
    ClearHistory,
    Language,
}

/// What a row says.
struct Line {
    /// What it is about, on the first row of its kind.
    heading: &'static str,
    text: String,
    /// What it has to do with the choice, or what a key does with it.
    status: &'static str,
}

impl SettingsPage {
    pub fn new(
        host: Entity<Host>,
        player: Entity<Player>,
        countdown: Entity<Countdown>,
        displays: Entity<Displays>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.observe(&host, |_, _, cx| cx.notify()),
            cx.observe(&player, |_, _, cx| cx.notify()),
            cx.observe(&countdown, |_, _, cx| cx.notify()),
            cx.observe(&displays, |_, _, cx| cx.notify()),
            cx.subscribe(&player, |this, _, event, cx| {
                if let PlayerEvent::SoundFontRefused = event {
                    this.has_failed = true;
                    cx.notify();
                }
            }),
        ];
        let speakers = player.read(cx).speakers();
        let looks = cx.spawn(async move |this, cx| {
            loop {
                let speakers = speakers.clone();
                let devices = cx.background_spawn(async move { speakers.list() }).await;
                if this.update(cx, |this, cx| this.found(devices, cx)).is_err() {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        });
        Self {
            host,
            player,
            countdown,
            displays,
            selected: Selection::default(),
            devices: Vec::new(),
            flash: Flash::default(),
            has_failed: false,
            asks_to_clear: false,
            _looks: looks,
            _subscriptions: subscriptions,
        }
    }

    /// The selection stays on its row when a device comes or goes.
    fn found(&mut self, devices: Vec<OutputDevice>, cx: &mut Context<Self>) {
        if self.devices == devices {
            return;
        }
        let selected = self.selected_choice(cx);
        self.devices = devices;
        let choices = self.choices(cx);
        let place = choices
            .iter()
            .position(|choice| Some(choice) == selected.as_ref());
        self.selected.follow(place, choices.len());
        cx.notify();
    }

    fn choices(&self, cx: &App) -> Vec<Choice> {
        let chosen = self.host.read(cx).chosen_speaker();
        let is_away = |id: &&str| self.devices.iter().all(|device| device.id != *id);
        let away = chosen.filter(is_away).map(str::to_owned);
        let devices = self.devices.iter().map(|device| device.id.clone());
        let speakers = devices.chain(away).map(Some);
        let speakers = std::iter::once(None).chain(speakers).map(Choice::Speaker);
        let others = [
            Choice::Volume,
            Choice::LyricDelay,
            Choice::SoundFont,
            Choice::LyricsDisplay,
            Choice::Countdown,
            Choice::TryCountdown,
            Choice::ClearHistory,
            Choice::Language,
        ];
        speakers.chain(others).collect()
    }

    fn selected_choice(&self, cx: &App) -> Option<Choice> {
        self.choices(cx).into_iter().nth(self.selected.place())
    }

    /// Moves the selection by some places, down when positive, and stops at both ends.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        self.asks_to_clear = false;
        self.selected.move_by(by, self.choices(cx).len());
        cx.notify();
    }

    /// Does what the selected row is for.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        self.has_failed = false;
        let was_asked = std::mem::take(&mut self.asks_to_clear);
        match self.selected_choice(cx) {
            Some(Choice::Speaker(id)) => self
                .host
                .update(cx, |host, cx| host.choose_speaker(id.as_deref(), cx)),
            Some(Choice::LyricDelay) => self.player.update(cx, Player::toggle_test),
            Some(Choice::SoundFont) => self.ask_for_sound_font(cx),
            Some(Choice::Countdown) => self.toggle_countdown(cx),
            Some(Choice::TryCountdown) => self.countdown.update(cx, Countdown::toggle_try),
            Some(Choice::ClearHistory) if was_asked => {
                self.host.update(cx, Host::clear_history);
            }
            Some(Choice::ClearHistory) => self.asks_to_clear = self.host.read(cx).has_history(),
            Some(Choice::Volume | Choice::LyricsDisplay | Choice::Language) | None => {}
        }
        cx.notify();
    }

    /// Makes the value of the selected row bigger, or smaller when negative, by some steps.
    pub fn change(&mut self, steps: i8, cx: &mut Context<Self>) {
        let choice = self.selected_choice(cx);
        if choice == Some(Choice::LyricsDisplay) {
            let displays = self.displays.clone();
            return displays.update(cx, |displays, cx| displays.move_lyrics(steps, cx));
        }
        self.host.update(cx, |host, cx| match choice {
            Some(Choice::Language) => {
                let language = Language::toward(steps);
                host.set_setting(LANGUAGE, language.code());
                language.show(cx);
            }
            Some(Choice::Volume) => host.change_volume(steps * VOLUME_STEP, cx),
            Some(Choice::LyricDelay) => {
                host.change_lyric_delay(i16::from(steps) * DELAY_STEP, cx);
            }
            _ => {}
        });
    }

    fn toggle_countdown(&mut self, cx: &mut Context<Self>) {
        let is_on = !self.countdown.read(cx).is_on();
        self.countdown
            .update(cx, |countdown, cx| countdown.set_on(is_on, cx));
        let value = if is_on { "on" } else { OFF };
        self.host
            .update(cx, |host, _| host.set_setting(COUNTDOWN, value));
    }

    fn ask_for_sound_font(&mut self, cx: &mut Context<Self>) {
        let files = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(words::CHOOSE_FILE.get(cx).into()),
        });
        let player = self.player.downgrade();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(files))) = files.await
                && let Some(file) = files.into_iter().next()
            {
                let _ = player.update(cx, |player, cx| {
                    player.use_sound_font(vec![file], Trouble::BadSoundFont, cx);
                });
            }
        })
        .detach();
    }

    fn describe(&self, choice: &Choice, cx: &App) -> Line {
        let player = self.player.read(cx);
        let line = |heading: Text, text, status| Line {
            heading: heading.get(cx),
            text,
            status,
        };
        match choice {
            Choice::Speaker(id) => self.describe_speaker(id.as_deref(), cx),
            Choice::Volume => {
                let volume = words::percent(player.volume().percent());
                line(words::VOLUME, volume, words::ARROW_KEYS)
            }
            Choice::LyricDelay => {
                let status = if player.is_testing() {
                    words::END_TEST.get(cx)
                } else {
                    words::TEST.get(cx)
                };
                let delay = words::lyric_delay(player.lyric_delay().ms()).get(cx);
                line(words::LYRIC_DELAY, delay, status)
            }
            Choice::SoundFont => {
                let name = player.sound_font().and_then(Path::file_name);
                let name = name.map(|name| name.to_string_lossy().into_owned());
                let name = name.unwrap_or_else(|| words::NO_FILE.get(cx).to_owned());
                line(words::SOUND_FONT, name, words::CHOOSE_FILE.get(cx))
            }
            Choice::LyricsDisplay => {
                let displays = self.displays.read(cx);
                let (text, status) = match displays.with_lyrics(cx) {
                    Some(display) => (display.name(), words::ARROW_KEYS),
                    None if displays.has_others() => {
                        (words::SAME_DISPLAY.into(), words::ARROW_KEYS)
                    }
                    None => (words::ONLY_DISPLAY.into(), ""),
                };
                line(words::LYRICS_ON, text.get(cx), status)
            }
            Choice::Countdown => {
                let is_on = self.countdown.read(cx).is_on();
                line(
                    words::COUNTDOWN,
                    words::on_or_off(is_on).get(cx).to_owned(),
                    "",
                )
            }
            Choice::TryCountdown => Line {
                heading: "",
                text: words::TRY.get(cx).to_owned(),
                status: words::TRY_KEY,
            },
            Choice::ClearHistory => {
                let (text, status) = if !self.host.read(cx).has_history() {
                    (words::NO_HISTORY, "")
                } else if self.asks_to_clear {
                    (words::CLEAR_HISTORY_QUESTION, words::CLEAR.get(cx))
                } else {
                    (words::CLEAR_HISTORY, "")
                };
                line(words::HISTORY, text.get(cx).to_owned(), status)
            }
            Choice::Language => Line {
                heading: words::LANGUAGE,
                text: words::language(Language::current(cx)).to_owned(),
                status: words::ARROW_KEYS,
            },
        }
    }

    fn describe_speaker(&self, id: Option<&str>, cx: &App) -> Line {
        let is_chosen = self.host.read(cx).chosen_speaker() == id;
        Line {
            heading: if id.is_none() {
                words::SPEAKER.get(cx)
            } else {
                ""
            },
            text: self.speaker_text(id, cx),
            status: if is_chosen { words::IN_USE.get(cx) } else { "" },
        }
    }

    fn speaker_text(&self, id: Option<&str>, cx: &App) -> String {
        let Some(id) = id else {
            let chosen = self.host.read(cx).chosen_speaker();
            let playing = self.player.read(cx).speaker();
            // Another one plays while the chosen one is there.
            let playing = playing.filter(|playing| chosen != Some(&playing.id));
            return words::system_speaker(playing.map(|playing| playing.name.as_str())).get(cx);
        };
        let device = self.devices.iter().find(|device| device.id == id);
        let away = || words::SPEAKER_AWAY.get(cx).to_owned();
        device.map_or_else(away, |device| device.name.clone())
    }
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_size = theme::text_size(window.viewport_size());
        let corner = countdown::corner(window.viewport_size());
        let beat = self.player.update(cx, |player, _| player.beat_place());
        if beat.is_some() {
            window.request_animation_frame();
        }
        let light = beat.map(|beat| self.flash.is_on(beat));
        let length = self.choices(cx).len();
        let row =
            move |this: &Self, place, cx: &Context<Self>| this.choice_row(place, text_size, cx);
        let list = self.selected.render("setting", length, cx, row);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background())
            .text_color(theme::text())
            .font_family(theme::FONT)
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(render_head(light, text_size, cx).pr(corner))
            .child(div().flex_1().min_h_0().py(text_size / 2.).child(list))
            .child(self.render_foot(text_size, cx))
    }
}

/// The name of the page, or the light of the test.
fn render_head(light: Option<bool>, text_size: Pixels, cx: &App) -> gpui::Div {
    let title = if light.is_some() {
        words::TEST_HINT
    } else {
        words::SETTINGS
    };
    let head = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(text_size)
        .p(text_size)
        .bg(theme::surface())
        .child(title.get(cx));
    // Small, so that it is no danger to anyone.
    head.children(light.map(|is_on| {
        let color = if is_on {
            theme::accent()
        } else {
            theme::background()
        };
        div()
            .flex_none()
            .debug_selector(|| "light".to_owned())
            .size(text_size * 1.5)
            .rounded_full()
            .bg(color)
    }))
}

impl SettingsPage {
    fn choice_row(
        &self,
        place: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let look = Look::new(place == self.selected.place(), true);
        let click = |this: &mut Self, place, cx: &mut Context<Self>| {
            // A double click starts with this, and may be the answer.
            this.asks_to_clear &= place == this.selected.place();
            this.selected.select(place);
            cx.notify();
        };
        let row = row(place, look, text_size, cx, click, Self::choose);
        let Some(choice) = self.choices(cx).into_iter().nth(place) else {
            return row;
        };
        let Line {
            heading,
            text,
            status,
        } = self.describe(&choice, cx);
        let muted = look.color(theme::muted());
        row.child(narrow(heading.to_owned(), 0.25, muted))
            .child(wide(text, look.color(theme::text())))
            .child(narrow(status.to_owned(), 0.25, muted))
    }

    /// The sentence for the user when something does not work.
    fn trouble(&self, cx: &App) -> Option<String> {
        let trouble = self.player.read(cx).trouble().map(words::trouble);
        let trouble = trouble.map(|trouble| trouble.get(cx));
        let refused = self
            .has_failed
            .then(|| words::SOUND_FONT_REFUSED.get(cx).to_owned());
        trouble.or(refused)
    }

    fn render_foot(&self, text_size: Pixels, cx: &App) -> impl IntoElement + use<> {
        let trouble = self.trouble(cx);
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(trouble.map(|trouble| div().text_color(theme::danger()).child(trouble)))
            .child(
                hints(text_size)
                    .child(hint(words::ENTER_KEY, words::CHOOSE.get(cx)))
                    .child(hint(words::ARROW_KEYS, words::CHANGE.get(cx)))
                    .child(hint(words::ESCAPE_KEY, words::BACK.get(cx))),
            )
    }
}

/// What the tests of the window look at.
#[cfg(test)]
impl SettingsPage {
    /// The text of every row, with a star before the ones in use.
    pub fn rows(&self, cx: &App) -> Vec<String> {
        let choices = self.choices(cx);
        let rows = choices.iter().map(|choice| self.describe(choice, cx));
        rows.map(|Line { text, status, .. }| {
            let star = if status == words::IN_USE.get(cx) {
                "* "
            } else {
                ""
            };
            format!("{star}{text}")
        })
        .collect()
    }

    /// The heading of every row and what it says at its end.
    pub fn ends_of_rows(&self, cx: &App) -> Vec<[&'static str; 2]> {
        let rows = self.choices(cx).into_iter();
        let rows = rows.map(|choice| self.describe(&choice, cx));
        rows.map(|line| [line.heading, line.status]).collect()
    }

    pub fn selected_row(&self, cx: &App) -> Option<String> {
        self.rows(cx).into_iter().nth(self.selected.place())
    }

    pub fn trouble_text(&self, cx: &App) -> Option<String> {
        self.trouble(cx)
    }
}
