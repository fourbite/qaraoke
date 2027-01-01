//! The experimental score: follows the singer during a song, and has the result when it is over.

use gpui::{App, Context, Entity, EventEmitter, Subscription, Task};
use qaraoke_engine::{Judge, Moment};
use qaraoke_song::Channel;

use crate::{
    host::Host,
    microphone::Microphone,
    player::{Player, PlayerEvent},
};

/// The setting that says whether a song gets a score, which it does until this is [`crate::settings_page::OFF`].
pub const SCORE: &str = "score";

pub struct Score {
    host: Entity<Host>,
    player: Entity<Player>,
    microphone: Entity<Microphone>,
    /// For the song that is on, with the channel that it takes for the guide melody.
    judge: Option<(Channel, Judge)>,
    /// Of the last song, until somebody takes it.
    result: Option<u8>,
    _following: Task<()>,
    _player_events: Subscription,
}

/// The note of a singer now, when somebody sings. It comes while the microphone listens, also when songs get no score. The notes
/// have only one reader, and this is it.
pub struct Sung(pub Option<f32>);

impl EventEmitter<Sung> for Score {}

impl Score {
    pub fn new(
        host: Entity<Host>,
        player: Entity<Player>,
        microphone: Entity<Microphone>,
        cx: &mut Context<Self>,
    ) -> Self {
        let heard = microphone.read(cx).heard();
        let following = cx.spawn(async move |this, cx| {
            while let Ok(moments) = heard.recv().await {
                let _ = this.update(cx, |this, cx| {
                    cx.emit(Sung(moments.last().and_then(|moment| moment.note)));
                    this.follow(&moments, cx);
                });
            }
        });
        Self {
            _player_events: cx.subscribe(&player, |this, _, event, cx| match event {
                PlayerEvent::Started => (this.judge, this.result) = (None, None),
                PlayerEvent::Finished => this.finish(cx),
                _ => {}
            }),
            host,
            player,
            microphone,
            judge: None,
            result: None,
            _following: following,
        }
    }

    /// Whether songs get a score. Never without a microphone.
    pub fn is_on(&self, cx: &App) -> bool {
        self.microphone.read(cx).chosen().is_some() && self.host.read(cx).wants_score()
    }

    fn follow(&mut self, moments: &[Moment], cx: &mut Context<Self>) {
        if !self.is_on(cx) {
            return;
        }
        let judge = &mut self.judge;
        self.player.update(cx, |player, _| {
            let Some((music, melody, key)) = player.melody() else {
                return;
            };
            // Somebody may choose another channel during the song.
            if judge.as_ref().is_none_or(|(channel, _)| *channel != melody) {
                *judge = Some((melody, Judge::new(&music, melody)));
            }
            let Some((_, judge)) = judge else { return };
            for moment in moments {
                if let Some(place) = player.lyric_place_at(moment.at) {
                    judge.hear(place, moment.note, key);
                }
            }
        });
    }

    /// The song came to its end. Its place in the history is still known.
    fn finish(&mut self, cx: &mut Context<Self>) {
        let judge = self.judge.take().filter(|_| self.is_on(cx));
        self.result = judge.and_then(|(_, judge)| judge.score());
        if let Some(score) = self.result {
            self.host.update(cx, |host, _| host.keep_score(score));
        }
    }

    /// The score of the song that has just ended, once.
    pub fn take(&mut self) -> Option<u8> {
        self.result.take()
    }
}
