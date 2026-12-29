//! What is remembered about the sound, and used again at the next start.

use gpui::Context;
use qaraoke_engine::Volume;

use super::Host;
use crate::player::LyricDelay;

/// The id of the device that the user chose, or nothing for the one of the system.
const SPEAKER: &str = "speaker";

/// In percent.
pub(super) const VOLUME: &str = "volume";

/// In milliseconds, for each device: a wireless speaker is later than the one of the computer.
fn lyric_delay(device: &str) -> String {
    format!("lyric_delay:{device}")
}

impl Host {
    fn number<T: std::str::FromStr>(&self, setting: &str) -> Option<T> {
        self.setting(setting)?.parse().ok()
    }

    /// The device that the user chose, which may be away.
    pub fn chosen_speaker(&self) -> Option<&str> {
        self.setting(SPEAKER).filter(|id| !id.is_empty())
    }

    pub fn choose_speaker(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let playing = self.player.read(cx).speaker();
        let plays = playing.is_some_and(|playing| id.is_none_or(|id| playing.id == id));
        // The song does not stop for nothing. A device that was away and is back does get it.
        if plays && self.chosen_speaker() == id {
            return;
        }
        self.set_setting(SPEAKER, id.unwrap_or_default());
        self.use_chosen_speaker(cx);
        cx.notify();
    }

    fn use_chosen_speaker(&self, cx: &mut Context<Self>) {
        let id = self.chosen_speaker().map(str::to_owned);
        self.player
            .update(cx, |player, cx| player.use_speaker(id, cx));
    }

    /// Makes everything louder by some percent, or quieter when negative.
    pub fn change_volume(&mut self, by: i8, cx: &mut Context<Self>) {
        let volume = self.player.read(cx).volume().percent();
        let volume = Volume::new(volume.saturating_add_signed(by));
        self.set_setting(VOLUME, &volume.percent().to_string());
        self.player
            .update(cx, |player, cx| player.set_volume(volume, cx));
    }

    /// Moves the lyrics later by some milliseconds, or earlier when negative, for the speaker that plays.
    pub fn change_lyric_delay(&mut self, by: i16, cx: &mut Context<Self>) {
        let player = self.player.read(cx);
        let Some(setting) = player.speaker().map(|speaker| lyric_delay(&speaker.id)) else {
            return;
        };
        let delay = LyricDelay::new(player.lyric_delay().ms() + by);
        self.set_setting(&setting, &delay.ms().to_string());
        self.player
            .update(cx, |player, cx| player.set_lyric_delay(delay, cx));
    }

    /// Before the first speaker opens.
    pub(super) fn restore_sound(&self, cx: &mut Context<Self>) {
        self.use_chosen_speaker(cx);
        self.restore_volume(cx);
    }

    pub(super) fn restore_volume(&self, cx: &mut Context<Self>) {
        if let Some(volume) = self.number(VOLUME) {
            self.player.update(cx, |player, cx| {
                player.set_volume(Volume::new(volume), cx);
            });
        }
    }

    /// Another speaker plays now.
    pub(super) fn restore_lyric_delay(&self, cx: &mut Context<Self>) {
        let speaker = self.player.read(cx).speaker();
        let delay = speaker.and_then(|speaker| self.number(&lyric_delay(&speaker.id)));
        let delay = LyricDelay::new(delay.unwrap_or_default());
        self.player
            .update(cx, |player, cx| player.set_lyric_delay(delay, cx));
    }
}
