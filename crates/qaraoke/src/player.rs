//! The song that is on, and the output it plays through.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use gpui::{AppContext, Context, EventEmitter, Task};
use qaraoke_engine::{Busy, Command, Controls, Output, OutputError, SoundFont};
use qaraoke_song::{LyricLine, Problem, Song};

use crate::reader;

/// How often the player looks whether the song has ended, and the progress on the picker moves.
const TICK: Duration = Duration::from_millis(250);

/// An open output with the player behind it.
pub struct Speaker {
    pub controls: Controls,
    pub device: Box<dyn Device>,
}

/// What the app asks of an audio device. The tests have one that plays to memory.
pub trait Device: Send {
    /// The time on the clock of the device.
    fn now(&self) -> Duration;
    fn is_lost(&self) -> bool;
}

impl Device for Output {
    fn now(&self) -> Duration {
        Output::now(self)
    }

    fn is_lost(&self) -> bool {
        Output::is_lost(self)
    }
}

pub type OpenSpeaker = Arc<dyn Fn(&SoundFont) -> Result<Speaker, OutputError> + Send + Sync>;

pub fn open_default_speaker(sound_font: &SoundFont) -> Result<Speaker, OutputError> {
    let (output, controls) = Output::open_default(sound_font)?;
    Ok(Speaker {
        controls,
        device: Box::new(output),
    })
}

/// Why nothing can be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    NoSoundFont,
    BadSoundFont,
    NoOutput,
    OutputLost,
    /// The song cannot be read.
    Song(Problem),
}

pub enum PlayerEvent {
    /// The SoundFont in this file works.
    SoundFontOpened(PathBuf),
    /// A song has started. It is the one that [`Player::song`] gives.
    Started,
    /// The song is over, or was ended by the user.
    Ended,
    /// The speaker of the song is gone. Another one opens for the song that was asked for last.
    CutOff,
    /// What was asked for last did not work. A song from before may still be on.
    Failed(Trouble),
}

/// The song that is on.
#[derive(Clone)]
pub struct SongOn {
    pub title: String,
    pub artist: Option<String>,
    pub lyrics: Vec<LyricLine>,
    pub length: Duration,
    /// What the user wants. The speaker is a little behind.
    pub is_playing: bool,
}

/// The place in the song that is heard now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub position: Duration,
    /// Whether it will be another one soon. Without that, nothing has to be drawn again.
    pub is_moving: bool,
}

enum Sound {
    Missing(Trouble),
    Opening,
    Ready(Speaker),
}

pub struct Player {
    open_speaker: OpenSpeaker,
    sound_font: Option<SoundFont>,
    sound: Sound,
    opening: Option<Task<()>>,
    reading: Option<Task<()>>,
    /// Read, and starts as soon as there is a speaker.
    next: Option<Song>,
    song: Option<SongOn>,
    ticking: Option<Task<()>>,
}

impl EventEmitter<PlayerEvent> for Player {}

impl Player {
    pub fn new(open_speaker: OpenSpeaker) -> Self {
        Self {
            open_speaker,
            sound_font: None,
            sound: Sound::Missing(Trouble::NoSoundFont),
            opening: None,
            reading: None,
            next: None,
            song: None,
            ticking: None,
        }
    }

    /// Opens a SoundFont, and the speaker with it.
    pub fn use_sound_font(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.set_sound(Sound::Opening, cx);
        let file = path.clone();
        let read = cx.background_spawn(async move { SoundFont::open(&file).ok() });
        self.opening = Some(cx.spawn(async move |this, cx| {
            let sound_font = read.await;
            let _ = this.update(cx, |this, cx| match sound_font {
                Some(sound_font) => {
                    cx.emit(PlayerEvent::SoundFontOpened(path));
                    this.open_speaker(sound_font, cx);
                }
                None => this.fail(Trouble::BadSoundFont, cx),
            });
        }));
    }

    fn open_speaker(&mut self, sound_font: SoundFont, cx: &mut Context<Self>) {
        self.sound_font = Some(sound_font.clone());
        self.set_sound(Sound::Opening, cx);
        let open = self.open_speaker.clone();
        let opened = cx.background_spawn(async move { open(&sound_font) });
        self.opening = Some(cx.spawn(async move |this, cx| {
            let speaker = opened.await;
            let _ = this.update(cx, |this, cx| match speaker {
                Ok(speaker) => {
                    this.set_sound(Sound::Ready(speaker), cx);
                    this.start_next(cx);
                    cx.notify();
                }
                Err(_) => this.fail(Trouble::NoOutput, cx),
            });
        }));
    }

    /// Letting go of a device takes about 50 ms, and nobody knows how long for one that is lost. So the
    /// old speaker goes in the background.
    fn set_sound(&mut self, sound: Sound, cx: &Context<Self>) {
        let old = std::mem::replace(&mut self.sound, sound);
        if let Sound::Ready(speaker) = old {
            cx.background_spawn(async move { drop(speaker) }).detach();
        }
    }

    /// Nothing can be heard any more, so no song is on.
    fn fail(&mut self, trouble: Trouble, cx: &mut Context<Self>) {
        self.set_sound(Sound::Missing(trouble), cx);
        self.cancel();
        self.song = None;
        cx.emit(PlayerEvent::Failed(trouble));
        cx.notify();
    }

    /// Why there is no sound, also before anyone wants to sing.
    pub fn trouble(&self) -> Option<Trouble> {
        match self.sound {
            Sound::Missing(trouble) => Some(trouble),
            _ => None,
        }
    }

    /// Reads a song and starts it. The one before goes on until then, and also when this one cannot
    /// be read.
    pub fn sing(&mut self, path: &Path, encoding: Option<String>, cx: &mut Context<Self>) {
        self.cancel();
        let path = path.to_owned();
        let song =
            cx.background_spawn(async move { reader::read_song(&path, encoding.as_deref()) });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let song = song.await;
            let _ = this.update(cx, |this, cx| match song {
                Ok(song) => {
                    this.next = Some(song);
                    this.start_next(cx);
                }
                Err(error) => {
                    cx.emit(PlayerEvent::Failed(Trouble::Song(error.problem)));
                }
            });
        }));
    }

    /// Forgets the song that was asked for, unless it has started.
    pub fn cancel(&mut self) {
        (self.reading, self.next) = (None, None);
    }

    fn start_next(&mut self, cx: &mut Context<Self>) {
        if self.next.is_none() {
            return;
        }
        match &self.sound {
            Sound::Opening => {}
            Sound::Ready(speaker) if !speaker.device.is_lost() => {
                if let Some(song) = self.next.take() {
                    self.start(song, cx);
                }
            }
            Sound::Ready(_) | Sound::Missing(_) => self.open_speaker_again(cx),
        }
    }

    /// The speaker may be back by now.
    fn open_speaker_again(&mut self, cx: &mut Context<Self>) {
        match self.sound_font.clone() {
            Some(sound_font) => {
                if self.song.take().is_some() {
                    cx.emit(PlayerEvent::CutOff);
                }
                self.open_speaker(sound_font, cx);
            }
            None => self.fail(self.trouble().unwrap_or(Trouble::NoSoundFont), cx),
        }
    }

    fn start(&mut self, song: Song, cx: &mut Context<Self>) {
        self.song = Some(SongOn {
            title: song.title,
            artist: song.artist,
            lyrics: song.lyrics,
            length: song.music.duration(),
            is_playing: false,
        });
        if self.send(Command::Load(Box::new(song.music)), cx) {
            self.play(cx);
        }
        if self.song.is_some() {
            cx.emit(PlayerEvent::Started);
        }
    }

    /// Gives whether the speaker takes it. One that does not is gone.
    fn send(&mut self, command: Command, cx: &mut Context<Self>) -> bool {
        let sent = match &mut self.sound {
            Sound::Ready(speaker) if !speaker.device.is_lost() => speaker.controls.send(command),
            _ => Err(Busy),
        };
        if sent.is_err() {
            self.fail(Trouble::OutputLost, cx);
        }
        sent.is_ok()
    }

    /// The song that is on, playing or paused.
    pub fn song(&self) -> Option<&SongOn> {
        self.song.as_ref()
    }

    /// Whether a song is on that does not play.
    fn is_paused(&self) -> bool {
        self.song.as_ref().is_some_and(|song| !song.is_playing)
    }

    fn is_playing(&self) -> bool {
        self.song.as_ref().is_some_and(|song| song.is_playing)
    }

    /// Goes on with a paused song. Without a song it does nothing, because the speaker still has the
    /// one before and would play that.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.is_paused() && self.send(Command::Play, cx) {
            self.set_playing(true, cx);
            self.tick_while_moving(cx);
        }
    }

    pub fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        if self.is_playing() {
            self.pause(cx);
        } else {
            self.play(cx);
        }
    }

    /// Holds the song until [`Player::play`].
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.is_playing() && self.send(Command::Pause, cx) {
            self.set_playing(false, cx);
        }
    }

    /// Ends the song that is on.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.song.is_some() && self.send(Command::Stop, cx) {
            self.end(cx);
        }
    }

    fn end(&mut self, cx: &mut Context<Self>) {
        self.song = None;
        cx.emit(PlayerEvent::Ended);
        cx.notify();
    }

    fn set_playing(&mut self, is_playing: bool, cx: &mut Context<Self>) {
        if let Some(song) = &mut self.song {
            song.is_playing = is_playing;
        }
        cx.notify();
    }

    /// Where the singer is, from the audio that was heard.
    pub fn place(&mut self) -> Place {
        let (Some(song), Sound::Ready(speaker)) = (&self.song, &mut self.sound) else {
            return Place::default();
        };
        let now = speaker.device.now();
        // The speaker may not know yet that the song should play.
        let is_moving = song.is_playing || speaker.controls.is_moving(now);
        Place {
            position: speaker.controls.position(now),
            is_moving: is_moving && !speaker.device.is_lost(),
        }
    }

    fn tick_while_moving(&mut self, cx: &mut Context<Self>) {
        self.ticking = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let Ok(Place {
                    is_moving: true, ..
                }) = this.update(cx, Self::tick)
                else {
                    return;
                };
            }
        }));
    }

    /// Notices what nobody pressed a key for: the end of the song, or of the speaker.
    fn tick(&mut self, cx: &mut Context<Self>) -> Place {
        let position = self.place().position;
        let is_lost = matches!(&self.sound, Sound::Ready(speaker) if speaker.device.is_lost());
        if is_lost {
            self.fail(Trouble::OutputLost, cx);
        } else if self
            .song
            .as_ref()
            .is_some_and(|song| position >= song.length)
        {
            self.end(cx);
        }
        cx.notify();
        self.place()
    }
}
