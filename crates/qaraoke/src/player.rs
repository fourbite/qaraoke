//! The song that is on, and the output it plays through.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};

use async_channel::{Receiver, Sender};
use gpui::{AppContext, BackgroundExecutor, Context, EventEmitter, Task};
use qaraoke_engine::{
    Clip, Command, Controls, Heard, Key, OutputError, SoundDevice, SoundFont, Speed, State,
    Strengths, Volume,
};
use qaraoke_library::SongSettings;
use qaraoke_song::{Beat, Channel, LyricLine, Music, Song, follow_melody};

use crate::{
    beat::{self, BeatPlace},
    ending,
    reader::{self, Melody, Plugins, Unread, Wanted},
    speakers::{Device, Speaker, Speakers},
};

/// How often the player looks whether the song has ended, and the progress on the picker moves.
const TICK: Duration = Duration::from_millis(250);

/// How far one press goes back or forward.
const STEP: Duration = Duration::from_secs(5);

/// How long the app waits before it looks for another speaker, and between two looks. The system also
/// needs a moment to choose its next one.
const LOOK_PAUSE: Duration = Duration::from_millis(500);

/// Why nothing can be heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    NoSoundFont,
    BadSoundFont,
    /// The SoundFont inside the app is missing or damaged.
    BadBundle,
    NoOutput,
    /// The app looks for another speaker, and the song that is on waits for it.
    OutputLost,
    /// The song cannot be read.
    Song(Unread),
}

pub enum PlayerEvent {
    /// The SoundFont in this file works.
    SoundFontOpened(PathBuf),
    /// A SoundFont does not work, and the one from before is still in use.
    SoundFontRefused,
    /// There is a speaker, which may be another one than before.
    SpeakerOpened,
    /// The speaker is gone. A song that is on waits for the next one.
    SpeakerLost,
    /// A song has started. It is the one that [`Player::song`] gives.
    Started,
    /// The song that is on counts as sung now, after this much of it. It comes once for a song, and before
    /// its end.
    Sung(Duration),
    /// The song that was on is gone, for whatever reason, after this much of it was heard. What comes next
    /// is told after this.
    Left(Duration),
    /// The song that is on has come to its end by itself. [`PlayerEvent::Left`] and [`PlayerEvent::Ended`] follow.
    Finished,
    /// The song is over, or was ended by the user.
    Ended,
    /// What was asked for last did not work. A song from before may still be on.
    Failed(Trouble),
}

/// What the speaker plays, for whoever compares a microphone with it. Another speaker puts its own in here.
/// Only the ends that take the sound share this. The audio callback waits for nobody.
pub type Played = Arc<Mutex<Option<Heard>>>;

/// The song that is on.
#[derive(Clone)]
pub struct SongOn {
    pub title: String,
    pub artist: Option<String>,
    pub lyrics: Vec<LyricLine>,
    pub length: Duration,
    /// What the user wants. The speaker is a little behind, and silent while the song is held.
    pub is_playing: bool,
    pub melody: Melody,
    tuning: Tuning,
    music: Arc<Music>,
    /// The place where it waits, while the speaker does not have it: there is none, or it plays the
    /// beats. What the user does in that time counts when the speaker gets the song.
    waits_at: Option<Duration>,
    /// The seconds of it that were heard, however often. A jump leaves out the ones in between.
    heard: HashSet<u64>,
    is_sung: bool,
    /// The music that somebody puts words on. It is no song of the queue, and nobody but the page for that hears
    /// of it.
    is_tried: bool,
}

impl SongOn {
    /// Music without words, which waits at this place.
    fn tried(music: Arc<Music>, speed: Speed, at: Duration) -> Self {
        let length = music.duration();
        Self {
            title: String::new(),
            artist: None,
            lyrics: Vec::new(),
            length,
            is_playing: true,
            melody: Melody::default(),
            tuning: Tuning {
                speed,
                ..Tuning::default()
            },
            music,
            waits_at: Some(at.min(length)),
            heard: HashSet::new(),
            is_sung: false,
            is_tried: true,
        }
    }

    /// It waits at its start.
    fn new(song: Song, melody: Melody, settings: &SongSettings) -> Self {
        let mut song_on = Self {
            title: song.title,
            artist: song.artist,
            lyrics: song.lyrics,
            length: song.music.duration(),
            is_playing: true,
            melody,
            tuning: Tuning::default(),
            music: Arc::new(song.music),
            waits_at: Some(Duration::ZERO),
            heard: HashSet::new(),
            is_sung: false,
            is_tried: false,
        };
        song_on.set_tuning(settings);
        song_on
    }

    /// Takes in what is heard now. Gives whether the song counts as sung from this moment on: when more
    /// than half of it was heard, or at its end. Whatever ends it later, this does not get lost.
    fn hear(&mut self, place: Place, has_ended: bool) -> bool {
        if place.is_moving {
            self.heard.insert(place.position.as_secs());
        }
        let counts = !self.is_tried && (has_ended || self.heard() * 2 > self.length);
        counts && !std::mem::replace(&mut self.is_sung, true)
    }

    /// How much of it was heard, in whole seconds. A part that was heard twice counts once.
    pub fn heard(&self) -> Duration {
        Duration::from_secs(self.heard.len() as u64).min(self.length)
    }

    /// Gives the tuning from before. The colour of the lyrics follows the guide melody, also while that
    /// is off.
    fn set_tuning(&mut self, settings: &SongSettings) -> Tuning {
        let melody = self.guide_channel(settings);
        follow_melody(&mut self.lyrics, &self.music, melody);
        let new = Tuning::new(self, settings);
        std::mem::replace(&mut self.tuning, new)
    }

    /// Everything a speaker has to know to go on with it.
    fn handover(&self, at: Duration, is_held: bool) -> Vec<Command> {
        let mut commands = vec![Command::Load(self.music.clone())];
        commands.extend(self.tuning.changes(Tuning::default()));
        if !at.is_zero() {
            commands.push(Command::Seek(at));
        }
        if self.is_playing && !is_held {
            commands.push(Command::Play);
        }
        commands
    }

    /// The channel of the guide melody: the choice of the user, or the guess.
    pub fn guide_channel(&self, settings: &SongSettings) -> Option<Channel> {
        let chosen = settings.guide_channel.and_then(Channel::from_number);
        chosen.or(self.melody.guess)
    }
}

/// How the speaker plays a song. The default is what it does with a new one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Tuning {
    key: Key,
    speed: Speed,
    melody: Option<Channel>,
    /// The guide melody, when it is off.
    silent: Option<Channel>,
}

impl Tuning {
    fn new(song: &SongOn, settings: &SongSettings) -> Self {
        let guide = song.guide_channel(settings);
        Self {
            key: Key::new(settings.key),
            speed: Speed::new(settings.speed),
            melody: guide,
            silent: guide.filter(|_| !settings.has_guide_melody),
        }
    }

    /// What to tell a speaker that plays the song in another way now.
    fn changes(self, before: Self) -> impl Iterator<Item = Command> {
        let has_other_silence = self.silent != before.silent;
        let mute = move |channel: Option<Channel>, is_muted| {
            let channel = channel.filter(|_| has_other_silence);
            channel.map(|channel| Command::Mute(channel, is_muted))
        };
        let changes = [
            (self.key != before.key).then_some(Command::Key(self.key)),
            (self.speed != before.speed).then_some(Command::Speed(self.speed)),
            (self.melody != before.melody).then_some(Command::Melody(self.melody)),
            mute(before.silent, false),
            mute(self.silent, true),
        ];
        changes.into_iter().flatten()
    }
}

/// How much later than the sound the lyrics are, in milliseconds. Earlier when negative.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LyricDelay(i16);

impl LyricDelay {
    /// Goes to the nearest one it can: up to a second either way.
    pub fn new(ms: i16) -> Self {
        Self(ms.clamp(-1000, 1000))
    }

    pub fn ms(self) -> i16 {
        self.0
    }

    /// When a sound is really heard that the speaker says is heard at this time.
    pub fn heard(self, says: Duration) -> Duration {
        Self(-self.0).apply(says, Speed::default())
    }

    /// The place that the lyrics show while this one is heard. The delay is time of the speaker, in which a slow
    /// song does not come as far.
    fn apply(self, heard: Duration, speed: Speed) -> Duration {
        let by = Duration::from_millis(self.0.unsigned_abs().into());
        let by = by * u32::from(speed.percent()) / 100;
        if self.0 < 0 {
            heard + by
        } else {
            heard.saturating_sub(by)
        }
    }
}

/// The place in the song that is heard now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub position: Duration,
    /// Whether it will be another one soon. Without that, nothing has to be drawn again.
    pub is_moving: bool,
}

/// A speaker that is open.
struct Open {
    controls: Controls,
    device: Box<dyn Device>,
    /// After the device, so that this goes when that one is gone.
    _is_open: Sender<()>,
}

impl Open {
    fn new(Speaker { controls, device }: Speaker, is_open: Sender<()>) -> Self {
        Self {
            controls,
            device,
            _is_open: is_open,
        }
    }
}

/// Where a speaker arrives that is being opened. When the app ends, nobody can take what a task gives, but this can
/// still be closed and emptied.
type Arrival = Receiver<Result<Open, OutputError>>;

enum Sound {
    Missing(Trouble),
    Opening,
    /// The speaker is gone and the app looks for another one, for as long as somebody needs it.
    Lost,
    Ready(Box<Open>),
}

pub struct Player {
    speakers: Arc<dyn Speakers>,
    /// The id of the device that the user chose. Without one, or when it is away, the system chooses.
    chosen: Option<String>,
    volume: Volume,
    /// For the speaker that is open.
    lyric_delay: LyricDelay,
    sound_font: Option<(PathBuf, SoundFont)>,
    sound: Sound,
    played: Played,
    opening: Option<Task<()>>,
    arrival: Option<Arrival>,
    /// Every speaker has a copy, from before it is opened until it is gone. Without this one the app ends, and
    /// no other speaker opens.
    is_open: Option<Sender<()>>,
    /// Closed when no speaker has a copy any more.
    all_gone: Receiver<()>,
    executor: BackgroundExecutor,
    /// Reads a SoundFont. The speaker goes on, or is looked for, in the meantime.
    loading: Option<Task<()>>,
    reading: Option<Task<()>>,
    /// Read, and starts as soon as there is a speaker.
    next: Option<(Song, Melody)>,
    /// For the song that was asked for last.
    next_settings: SongSettings,
    song: Option<SongOn>,
    /// Every song waits, whatever the user wants.
    is_held: bool,
    /// The speaker plays the beats of the timing test, and the song waits.
    is_testing: bool,
    /// The short sound that began last. It may be over by now.
    last_sound: Option<Weak<Clip>>,
    ticking: Option<Task<()>>,
}

impl EventEmitter<PlayerEvent> for Player {}

impl Drop for Player {
    /// With the last window, this goes before the app hears that it should quit.
    fn drop(&mut self) {
        self.let_go();
    }
}

/// The speaker.
impl Player {
    pub fn new(speakers: Arc<dyn Speakers>, cx: &Context<Self>) -> Self {
        let (is_open, all_gone) = async_channel::bounded(1);
        Self {
            speakers,
            chosen: None,
            volume: Volume::default(),
            lyric_delay: LyricDelay::default(),
            sound_font: None,
            sound: Sound::Missing(Trouble::NoSoundFont),
            played: Played::default(),
            opening: None,
            arrival: None,
            is_open: Some(is_open),
            all_gone,
            executor: cx.background_executor().clone(),
            loading: None,
            reading: None,
            next: None,
            next_settings: SongSettings::default(),
            song: None,
            is_held: false,
            is_testing: false,
            last_sound: None,
            ticking: None,
        }
    }

    /// Holds up the end of the app until every speaker is gone, also one that is still being opened: macOS keeps
    /// the session of a program that ends before that, and its sound service stays busy with it.
    pub fn let_go_at_end(&mut self, cx: &mut Context<Self>) {
        cx.on_app_quit(|this, _| {
            this.let_go();
            async {}
        })
        .detach();
        ending::wait_until_closed(self.all_gone.clone(), cx).detach();
    }

    fn let_go(&mut self) {
        (self.is_open, self.opening) = (None, None);
        self.refuse_arrival();
        self.set_sound(Sound::Opening);
    }

    /// The speaker that is being opened is not wanted any more, also when it has just arrived.
    fn refuse_arrival(&mut self) {
        if let Some(arrival) = self.arrival.take() {
            arrival.close();
            if let Ok(Ok(speaker)) = arrival.try_recv() {
                self.send_away(speaker);
            }
        }
    }

    /// Opens the first of these SoundFonts that works, and the speaker with it. When none does, the one from
    /// before stays, or without one that is this trouble.
    pub fn use_sound_font(
        &mut self,
        files: Vec<PathBuf>,
        trouble: Trouble,
        cx: &mut Context<Self>,
    ) {
        if self.sound_font.is_none() {
            self.set_sound(Sound::Opening);
        }
        let read = cx.background_spawn(async move {
            let open = |file: PathBuf| Some((SoundFont::open(&file).ok()?, file));
            files.into_iter().find_map(open)
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let opened = read.await;
            let _ = this.update(cx, |this, cx| match opened {
                Some((sound_font, file)) => {
                    this.sound_font = Some((file.clone(), sound_font));
                    cx.emit(PlayerEvent::SoundFontOpened(file));
                    this.open_speaker(cx);
                }
                None if this.sound_font.is_some() => cx.emit(PlayerEvent::SoundFontRefused),
                None => this.fail(trouble, cx),
            });
        }));
    }

    /// The file with the sounds that are in use.
    pub fn sound_font(&self) -> Option<&Path> {
        self.sound_font.as_ref().map(|(path, _)| path.as_path())
    }

    /// Plays through the device with this id, or without one through the device of the system.
    pub fn use_speaker(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        self.chosen = id;
        if self.sound_font.is_some() {
            self.open_speaker(cx);
        }
    }

    pub fn speakers(&self) -> Arc<dyn Speakers> {
        self.speakers.clone()
    }

    fn device(&self) -> Option<&dyn Device> {
        match &self.sound {
            Sound::Ready(speaker) => Some(speaker.device.as_ref()),
            _ => None,
        }
    }

    /// The device that plays, which is not the chosen one while that is away.
    pub fn speaker(&self) -> Option<&SoundDevice> {
        self.device().map(Device::about)
    }

    /// The frames in a buffer of the device that plays, when that is known.
    pub fn buffer_size(&self) -> Option<u32> {
        self.device()?.buffer_size()
    }

    pub fn volume(&self) -> Volume {
        self.volume
    }

    pub fn set_volume(&mut self, volume: Volume, cx: &mut Context<Self>) {
        self.volume = volume;
        if let Sound::Ready(speaker) = &mut self.sound {
            speaker.controls.set_volume(volume);
        }
        cx.notify();
    }

    pub fn lyric_delay(&self) -> LyricDelay {
        self.lyric_delay
    }

    pub fn set_lyric_delay(&mut self, delay: LyricDelay, cx: &mut Context<Self>) {
        self.lyric_delay = delay;
        cx.notify();
    }

    /// Opens a speaker in the place of the one from before. The song goes on with it.
    fn open_speaker(&mut self, cx: &mut Context<Self>) {
        self.set_aside();
        self.set_sound(Sound::Opening);
        self.look_for_speaker(cx);
    }

    /// The song waits at its place for the next speaker.
    fn lose_speaker(&mut self, cx: &mut Context<Self>) {
        cx.emit(PlayerEvent::SpeakerLost);
        if !self.needs_speaker() {
            return self.open_speaker(cx);
        }
        self.set_aside();
        self.set_sound(Sound::Lost);
        self.look_for_speaker(cx);
    }

    fn needs_speaker(&self) -> bool {
        self.song.is_some() || self.is_testing
    }

    fn look_for_speaker(&mut self, cx: &mut Context<Self>) {
        if self.sound_font.is_none() {
            return self.fail(self.trouble().unwrap_or(Trouble::NoSoundFont), cx);
        }
        let has_to_wait = matches!(self.sound, Sound::Lost);
        self.opening = Some(cx.spawn(async move |this, cx| {
            if has_to_wait {
                cx.background_executor().timer(LOOK_PAUSE).await;
            }
            // Nothing here may belong to a speaker, because this task still exists when the app ends.
            while let Ok(Some(arrived)) = this.update(cx, Self::begin_opening)
                && let Ok(opened) = arrived.recv().await
                && let Ok(true) = this.update(cx, |this, cx| this.speaker_opened(opened, cx))
            {
                cx.background_executor().timer(LOOK_PAUSE).await;
            }
        }));
        cx.notify();
    }

    /// Opens a speaker in the background and gives the place where it arrives. `None` when the app ends.
    fn begin_opening(&mut self, cx: &mut Context<Self>) -> Option<Arrival> {
        self.refuse_arrival();
        let ((_, sound_font), is_open) = self.sound_font.clone().zip(self.is_open.clone())?;
        let (speakers, chosen) = (self.speakers.clone(), self.chosen.clone());
        let (arrives, arrived) = async_channel::bounded(1);
        self.arrival = Some(arrived.clone());
        cx.background_spawn(async move {
            let opened = speakers.open(chosen.as_deref(), &sound_font);
            // One that nobody wants any more goes again here.
            let _ = arrives.try_send(opened.map(|speaker| Open::new(speaker, is_open)));
        })
        .detach();
        Some(arrived)
    }

    /// Gives whether the app has to look again.
    fn speaker_opened(
        &mut self,
        opened: Result<Open, OutputError>,
        cx: &mut Context<Self>,
    ) -> bool {
        match opened {
            Ok(mut speaker) => {
                // Before the first song, so that this one is never louder.
                speaker.controls.set_volume(self.volume);
                let mut played = self.played.lock().unwrap_or_else(PoisonError::into_inner);
                *played = speaker.controls.take_played();
                drop(played);
                self.set_sound(Sound::Ready(Box::new(speaker)));
                cx.emit(PlayerEvent::SpeakerOpened);
                let has_next = self.next.is_some();
                self.start_next(cx);
                // During the test, the next song waits like any other.
                if !has_next || self.is_testing {
                    self.hand_over(cx);
                }
                false
            }
            Err(_) if self.needs_speaker() => {
                self.set_sound(Sound::Lost);
                cx.notify();
                true
            }
            Err(_) => {
                self.fail(Trouble::NoOutput, cx);
                false
            }
        }
    }

    /// Notes where the song is, before the speaker gets something else to do.
    fn set_aside(&mut self) {
        let at = self.place().position;
        if let Some(song) = &mut self.song {
            song.waits_at = Some(at);
        }
    }

    /// Gives the speaker what it should play now: the beats, the song that waits, or silence.
    fn hand_over(&mut self, cx: &mut Context<Self>) {
        let commands = match &self.song {
            _ if self.is_testing => vec![Command::Load(beat::beats()), Command::Play],
            Some(song) => song.handover(song.waits_at.unwrap_or_default(), self.is_held),
            None => vec![Command::Stop],
        };
        let Sound::Ready(speaker) = &mut self.sound else {
            return;
        };
        let is_lost = speaker.device.is_lost();
        let mut commands = commands.into_iter();
        if is_lost || commands.any(|command| speaker.controls.send(command).is_err()) {
            return self.lose_speaker(cx);
        }
        if let Some(song) = self.song.as_mut().filter(|_| !self.is_testing) {
            song.waits_at = None;
        }
        self.keep_looking(cx);
        cx.notify();
    }

    fn set_sound(&mut self, sound: Sound) {
        let old = std::mem::replace(&mut self.sound, sound);
        if let Sound::Ready(speaker) = old {
            self.send_away(*speaker);
        }
    }

    /// Letting go of a device takes about 50 ms, and nobody knows how long for one that is lost. So the
    /// speaker goes in the background, without a sound.
    fn send_away(&self, mut speaker: Open) {
        let _ = speaker.controls.send(Command::Stop);
        let work = move || drop(speaker);
        self.executor.spawn_blocking(work).detach();
    }

    /// Nothing can be heard any more, so no song is on.
    fn fail(&mut self, trouble: Trouble, cx: &mut Context<Self>) {
        self.set_sound(Sound::Missing(trouble));
        self.cancel();
        self.leave_song(cx);
        self.is_testing = false;
        cx.emit(PlayerEvent::Failed(trouble));
        cx.notify();
    }

    /// Why there is no sound, also before anyone wants to sing.
    pub fn trouble(&self) -> Option<Trouble> {
        match self.sound {
            Sound::Missing(trouble) => Some(trouble),
            Sound::Lost => Some(Trouble::OutputLost),
            Sound::Opening | Sound::Ready(_) => None,
        }
    }

    pub fn is_testing(&self) -> bool {
        self.is_testing
    }

    /// Starts or ends the test of the lyric timing. The song waits for its end. While every song is held,
    /// there is no test either.
    pub fn toggle_test(&mut self, cx: &mut Context<Self>) {
        if self.is_testing {
            self.end_test(cx);
        } else if matches!(self.sound, Sound::Ready(_)) && !self.is_held {
            self.set_aside();
            self.is_testing = true;
            self.hand_over(cx);
        }
    }

    /// Plays a short sound over whatever is on, or lets the one that is on fade. Without a speaker, or during the test of
    /// the lyric timing, there is none.
    pub fn play_sound(&mut self, sound: Option<Arc<Clip>>) {
        let is_free = !self.is_testing || sound.is_none();
        if let Sound::Ready(speaker) = &mut self.sound
            && is_free
        {
            self.last_sound = sound.as_ref().map(Arc::downgrade);
            // One that is lost is noticed soon, and nobody misses the sound.
            let _ = speaker.controls.send(Command::Sound(sound));
        }
    }

    /// Lets the sound fade when the last one was one of these. That of somebody else goes on.
    pub fn end_sound_of(&mut self, clips: &[Arc<Clip>]) {
        let last = self.last_sound.as_ref().and_then(Weak::upgrade);
        if last.is_some_and(|last| clips.iter().any(|clip| Arc::ptr_eq(clip, &last))) {
            self.play_sound(None);
        }
    }

    pub fn end_test(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.is_testing) {
            self.hand_over(cx);
            cx.notify();
        }
    }

    /// Where the beats of the test are, while there is one.
    pub fn beat_place(&mut self) -> Option<BeatPlace> {
        let Sound::Ready(speaker) = &mut self.sound else {
            return None;
        };
        if !self.is_testing {
            return None;
        }
        let heard = speaker.controls.position(speaker.device.now());
        Some(BeatPlace {
            heard,
            shown: self.lyric_delay.apply(heard, Speed::default()),
        })
    }
}

/// The song.
impl Player {
    /// Reads a song and starts it. The one before goes on until then, and also when this one cannot
    /// be read.
    pub fn sing(
        &mut self,
        path: &Path,
        settings: SongSettings,
        plugins: Plugins,
        cx: &mut Context<Self>,
    ) {
        self.cancel();
        let path = path.to_owned();
        let encoding = settings.encoding.clone();
        self.next_settings = settings;
        let wanted = Wanted::default();
        let cancelled = wanted.cancelled();
        let song = cx.background_spawn(async move {
            reader::read_song(&path, encoding.as_deref(), &plugins, &cancelled)
        });
        self.reading = Some(cx.spawn(async move |this, cx| {
            let _wanted = wanted;
            let song = song.await;
            let _ = this.update(cx, |this, cx| match song {
                Ok(song) => {
                    this.next = Some(song);
                    this.start_next(cx);
                }
                Err(why) => cx.emit(PlayerEvent::Failed(Trouble::Song(why))),
            });
        }));
    }

    /// The song that was asked for starts with these. Its words are read already, or soon.
    pub fn prepare(&mut self, settings: SongSettings) {
        self.next_settings = settings;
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
            Sound::Opening | Sound::Lost => {}
            Sound::Ready(speaker) if !speaker.device.is_lost() => {
                if let Some(song) = self.next.take() {
                    self.start(song, cx);
                }
            }
            Sound::Ready(_) => self.lose_speaker(cx),
            // It may be back by now.
            Sound::Missing(_) => self.open_speaker(cx),
        }
    }

    fn start(&mut self, (song, melody): (Song, Melody), cx: &mut Context<Self>) {
        self.leave_song(cx);
        self.song = Some(SongOn::new(song, melody, &self.next_settings));
        if !self.is_testing {
            self.hand_over(cx);
        }
        cx.emit(PlayerEvent::Started);
    }

    /// Plays the song that is on with these settings.
    pub fn tune(&mut self, settings: &SongSettings, cx: &mut Context<Self>) {
        let Some(song) = &mut self.song else {
            return;
        };
        let before = song.set_tuning(settings);
        for change in song.tuning.changes(before) {
            self.send(change, cx);
        }
        cx.notify();
    }

    /// Gives the song that is on its words in another encoding. The sound goes on. [`Player::tune`] has to
    /// come after this, because the guess of the guide melody can be another one.
    pub fn set_words(&mut self, song: Song, melody: Melody, cx: &mut Context<Self>) {
        if let Some(on) = &mut self.song {
            (on.title, on.artist, on.lyrics) = (song.title, song.artist, song.lyrics);
            on.melody = melody;
            cx.notify();
        }
    }

    /// Goes back a few seconds, to the start at most.
    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        let to = self.place().position.saturating_sub(STEP);
        self.go_to(to, cx);
    }

    /// Goes forward a few seconds. At the end, the song is over.
    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        let to = self.place().position + STEP;
        self.go_to(to, cx);
    }

    /// Goes to this place. At the end, the song is over.
    pub fn go_to(&mut self, place: Duration, cx: &mut Context<Self>) {
        self.send(Command::Seek(place), cx);
        // The speaker may have come to the end already, and then it waits at the new place.
        if self.is_playing() && !self.is_held {
            self.send(Command::Play, cx);
        }
        cx.notify();
    }

    /// Tells the speaker about the song that is on. While that one waits, the speaker gets all of it later.
    fn send(&mut self, command: Command, cx: &mut Context<Self>) {
        let place = match &command {
            Command::Seek(place) => Some(*place),
            _ => None,
        };
        let Some(song) = &self.song else {
            return;
        };
        let has_it = song.waits_at.is_none();
        let sent = match &mut self.sound {
            Sound::Ready(speaker) if has_it && !speaker.device.is_lost() => {
                speaker.controls.send(command).is_ok()
            }
            _ => false,
        };
        if has_it && !sent {
            self.lose_speaker(cx);
        }
        if let Some(song) = &mut self.song
            && let (Some(waits_at), Some(place)) = (&mut song.waits_at, place)
        {
            *waits_at = place.min(song.length);
        }
    }

    /// The song that is on, playing or paused.
    pub fn song(&self) -> Option<&SongOn> {
        self.song.as_ref().filter(|song| !song.is_tried)
    }

    /// Plays music that is no song of the queue, from this place on. Without a speaker it waits there for one.
    pub fn try_out(
        &mut self,
        music: Arc<Music>,
        speed: Speed,
        at: Duration,
        cx: &mut Context<Self>,
    ) {
        self.leave_song(cx);
        self.song = Some(SongOn::tried(music, speed, at));
        if matches!(self.sound, Sound::Missing(_)) {
            self.open_speaker(cx);
        } else {
            self.hand_over(cx);
        }
        cx.notify();
    }

    /// The music goes on at the same place with another speed.
    pub fn set_tried_speed(&mut self, speed: Speed, cx: &mut Context<Self>) {
        if let Some(song) = self.song.as_mut().filter(|song| song.is_tried) {
            song.tuning.speed = speed;
            self.send(Command::Speed(speed), cx);
        }
    }

    /// Whether the music from [`Player::try_out`] is there, playing or paused.
    pub fn is_trying(&self) -> bool {
        self.song.as_ref().is_some_and(|song| song.is_tried)
    }

    /// Takes the music from [`Player::try_out`] away, and nothing else.
    pub fn end_try_out(&mut self, cx: &mut Context<Self>) {
        if self.is_trying() {
            self.send(Command::Stop, cx);
            self.song = None;
            cx.notify();
        }
    }

    /// Whether a song is on that does not play.
    fn is_paused(&self) -> bool {
        self.song.as_ref().is_some_and(|song| !song.is_playing)
    }

    /// Whether the user wants to hear the song that is on.
    pub fn is_playing(&self) -> bool {
        self.song.as_ref().is_some_and(|song| song.is_playing)
    }

    /// Whether somebody can sing along now: a song is on, and nothing holds it but a missing speaker. Nobody sings to
    /// music that somebody only puts words on.
    pub fn wants_voice(&self) -> bool {
        self.song().is_some_and(|song| song.is_playing) && !self.is_held && !self.is_testing
    }

    /// Goes on with a paused song. Without a song it does nothing, because the speaker still has the
    /// one before and would play that.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        // One that is held has to wait for more than that.
        if self.is_paused() {
            if !self.is_held {
                self.send(Command::Play, cx);
            }
            self.set_playing(true, cx);
        }
    }

    /// Lets every song wait, also one that starts later, until this is called with `false`. A song that
    /// the user paused stays paused then.
    pub fn hold(&mut self, is_held: bool, cx: &mut Context<Self>) {
        if self.is_held == is_held {
            return;
        }
        self.is_held = is_held;
        self.end_test(cx);
        let command = if is_held {
            Command::Pause
        } else {
            Command::Play
        };
        // A song that has just ended is still heard for a moment, and would start again from Play.
        if self.is_playing() && !self.has_ended() {
            self.send(command, cx);
        }
        cx.notify();
    }

    /// Whether the speaker has all of the song.
    fn has_ended(&mut self) -> bool {
        match &mut self.sound {
            Sound::Ready(speaker) => speaker.controls.state() == State::Ended,
            _ => false,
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
        if self.is_playing() {
            self.send(Command::Pause, cx);
            self.set_playing(false, cx);
        }
    }

    /// Ends the song that is on.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.song().is_some() {
            self.send(Command::Stop, cx);
            self.end(cx);
        }
    }

    fn leave_song(&mut self, cx: &mut Context<Self>) {
        if let Some(song) = self.song.take().filter(|song| !song.is_tried) {
            cx.emit(PlayerEvent::Left(song.heard()));
        }
    }

    /// A song goes, and music that somebody works on stands still.
    fn come_to_end(&mut self, cx: &mut Context<Self>) {
        if self.is_trying() {
            self.pause(cx);
        } else {
            cx.emit(PlayerEvent::Finished);
            self.end(cx);
        }
    }

    fn end(&mut self, cx: &mut Context<Self>) {
        self.leave_song(cx);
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
        let Some(song) = &self.song else {
            return Place::default();
        };
        if let Some(position) = song.waits_at {
            return Place {
                position,
                is_moving: false,
            };
        }
        let Sound::Ready(speaker) = &mut self.sound else {
            return Place::default();
        };
        let now = speaker.device.now();
        // The speaker may not know yet that the song should play.
        let is_moving = (song.is_playing && !self.is_held) || speaker.controls.is_moving(now);
        Place {
            position: speaker.controls.position(now),
            is_moving: is_moving && !speaker.device.is_lost(),
        }
    }

    /// The same for the lyrics, with the setting for this speaker.
    pub fn lyric_place(&mut self) -> Place {
        let place = self.place();
        let speed = self.song.as_ref().map(|song| song.tuning.speed);
        Place {
            position: (self.lyric_delay).apply(place.position, speed.unwrap_or_default()),
            ..place
        }
    }

    /// The place that the lyrics showed at a moment that has passed, on the clock of the speaker. `None` when nobody
    /// knows, or when the song stood still then.
    pub fn lyric_place_at(&mut self, time: Duration) -> Option<Duration> {
        let song = self.song.as_ref()?;
        let (is_on, speed) = (song.waits_at.is_none(), song.tuning.speed);
        match &mut self.sound {
            Sound::Ready(speaker) if is_on => {
                let place = speaker.controls.place_at(time)?;
                Some(self.lyric_delay.apply(place, speed))
            }
            _ => None,
        }
    }

    /// The music of the song that is on, with the channel of its guide melody and the key it is played in. `None`
    /// without a guide melody.
    pub fn melody(&self) -> Option<(Arc<Music>, Channel, Key)> {
        let song = self.song.as_ref()?;
        Some((song.music.clone(), song.tuning.melody?, song.tuning.key))
    }

    /// Which beat is on at the place that the lyrics show.
    pub fn beat(&mut self) -> Option<Beat> {
        let place = self.lyric_place().position;
        Some(self.song()?.music.beat_at(place))
    }

    pub fn played(&self) -> Played {
        self.played.clone()
    }

    /// How strong the instruments are at the place that the lyrics show. A song that waits is silent.
    pub fn strengths(&mut self) -> Strengths {
        let place = self.lyric_place().position;
        let song = self.song.as_ref();
        let is_on = song.is_some_and(|song| song.waits_at.is_none());
        match &mut self.sound {
            Sound::Ready(speaker) if is_on => speaker.controls.strengths(place),
            _ => Strengths::default(),
        }
    }

    /// Looks at the song and the speaker now and then. Also during a pause and without a song, so that the
    /// settings are about the speaker that will play.
    fn keep_looking(&mut self, cx: &mut Context<Self>) {
        self.ticking = Some(cx.spawn(async move |this, cx| {
            let mut was_moving = true;
            loop {
                cx.background_executor().timer(TICK).await;
                let Ok(Some(is_moving)) = this.update(cx, |this, cx| this.tick(was_moving, cx))
                else {
                    return;
                };
                was_moving = is_moving;
            }
        }));
    }

    /// Notices what nobody pressed a key for: the end of the song, or of the speaker. Gives whether the
    /// song moves, or `None` when there is nothing to look at any more.
    fn tick(&mut self, was_moving: bool, cx: &mut Context<Self>) -> Option<bool> {
        if matches!(&self.sound, Sound::Ready(speaker) if speaker.device.is_lost()) {
            self.lose_speaker(cx);
        }
        let place = self.place();
        let has_ended = |song: &SongOn| song.waits_at.is_none() && place.position >= song.length;
        let has_ended = self.song.as_ref().is_some_and(has_ended);
        if let Some(song) = &mut self.song
            && song.hear(place, has_ended)
        {
            cx.emit(PlayerEvent::Sung(song.heard()));
        }
        if has_ended {
            self.come_to_end(cx);
        }
        // A paused song needs no new picture.
        if was_moving || place.is_moving {
            cx.notify();
        }
        let has_speaker = matches!(self.sound, Sound::Ready(_));
        (has_speaker || self.needs_speaker()).then_some(place.is_moving)
    }
}
