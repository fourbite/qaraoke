//! Plays a queue that never ends, and does to it what the schedule says.

use std::{
    cell::RefCell,
    fs, io,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use fastrand::Rng;
use gpui::{AppContext, Context, Entity, Subscription, Task};
use qaraoke::{
    host::{Host, HostEvent},
    microphone::Microphone,
    microphones::Microphones,
    player::{Player, PlayerEvent, Trouble},
};
use qaraoke_library::{News, SongSettings};

use crate::{
    busy::Busy,
    report::Report,
    schedule::{Action, schedule},
    songs::write_songs,
    speakers::Removable,
};

/// How often the run is looked at.
const LOOK: Duration = Duration::from_millis(250);

/// How often the scripts hear of a new beat.
const BEAT_LOOK: Duration = Duration::from_millis(50);

/// A song that does not move for this long, while it should, stands still. This also sees a device that
/// stops asking for sound, which no callback can count.
const PATIENCE: Duration = Duration::from_secs(1);

/// How much longer a speaker may take that was just given back.
const OPENING: Duration = Duration::from_secs(4);

/// How long the first speaker may take.
const START: Duration = Duration::from_secs(60);

/// How long it may take until songs that were copied are found.
pub const FINDING: Duration = Duration::from_secs(10);

/// Songs that wait in the queue.
const WAITING: usize = 3;

pub struct Setup {
    pub data_folder: PathBuf,
    pub sound_font: PathBuf,
    /// The folder for the songs that come and go during the run, inside one of the library.
    pub new_folder: PathBuf,
    pub new_songs: usize,
    /// In percent.
    pub volume: u8,
    /// How many scripts work at the same time.
    pub scripts: usize,
    pub seed: u64,
    pub length: Duration,
    pub speakers: Arc<Removable>,
    pub microphones: Arc<dyn Microphones>,
    /// The id of the one that listens during the songs.
    pub microphone: Option<String>,
    /// How much memory is in use, if that is known.
    pub memory: fn() -> Option<u64>,
    /// How many panics there were so far.
    pub panics: fn() -> usize,
}

pub struct Party {
    setup: Setup,
    report: Rc<RefCell<Report>>,
    pub host: Entity<Host>,
    pub player: Entity<Player>,
    microphone: Entity<Microphone>,
    songs: Vec<PathBuf>,
    has_new_songs: bool,
    /// Copies songs or takes them away.
    changing: Option<Task<()>>,
    /// How many songs the library should have soon, and since when, on the clock of the computer: the
    /// library works in real time, also in a test.
    pub awaited: Option<(usize, Instant)>,
    rng: Rng,
    start: Instant,
    has_begun: bool,
    is_over: bool,
    is_away: bool,
    is_paused: bool,
    /// Where the song was at the last look, and since when it is there.
    place: (Duration, Instant),
    panics: usize,
    busy: Busy,
    actions: Option<Task<()>>,
    _looks: Task<()>,
    _subscriptions: [Subscription; 2],
}

impl Party {
    pub fn new(setup: Setup, report: Rc<RefCell<Report>>, cx: &mut Context<Self>) -> Self {
        let player = cx.new(|cx| Player::new(setup.speakers.clone(), cx));
        let host = cx.new(|cx| {
            let clock = || jiff::Timestamp::now().to_zoned_datetime(jiff::tz::TimeZone::UTC);
            let clock = Rc::new(clock);
            Host::new(setup.data_folder.clone(), player.clone(), clock, false, cx)
        });
        let microphone = cx
            .new(|cx| Microphone::new(setup.microphones.clone(), host.clone(), player.clone(), cx));
        let subscriptions = [
            cx.subscribe(&player, |this, _, event, cx| this.on_player(event, cx)),
            cx.subscribe(&host, |this, _, event, cx| this.on_host(event, cx)),
        ];
        let looks = cx.spawn(async move |this, cx| {
            while let Ok(false) = this.update(cx, |this, cx| {
                this.look(cx);
                this.is_over
            }) {
                cx.background_executor().timer(LOOK).await;
            }
        });
        let now = cx.background_executor().now();
        let scripts = setup.scripts;
        if scripts > 0 {
            cx.spawn(async move |this, cx| {
                while let Ok(false) = this.update(cx, Self::tell_beat) {
                    cx.background_executor().timer(BEAT_LOOK).await;
                }
            })
            .detach();
        }
        Self {
            rng: Rng::with_seed(setup.seed),
            panics: (setup.panics)(),
            setup,
            report,
            host,
            player,
            microphone,
            songs: Vec::new(),
            has_new_songs: false,
            changing: None,
            awaited: None,
            start: now,
            has_begun: false,
            is_over: false,
            is_away: false,
            is_paused: false,
            place: (Duration::ZERO, now),
            busy: Busy::new(scripts),
            actions: None,
            _looks: looks,
            _subscriptions: subscriptions,
        }
    }

    /// Gives whether the party is over.
    fn tell_beat(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some(beat) = self.player.update(cx, |player, _| player.beat()) {
            self.busy.follow(beat);
        }
        if self.is_over && self.busy.is_there() {
            let stopped = self.busy.stopped();
            self.note(&format!("scripts that were stopped: {stopped}"), cx);
        }
        self.is_over
    }

    pub fn is_over(&self) -> bool {
        self.is_over
    }

    fn time(&self, cx: &Context<Self>) -> Duration {
        cx.background_executor().now() - self.start
    }

    fn note(&self, text: &str, cx: &Context<Self>) {
        self.report.borrow_mut().at(self.time(cx), text);
    }

    fn error(&self, text: &str, cx: &Context<Self>) {
        self.report.borrow_mut().error(self.time(cx), text);
    }

    fn on_player(&mut self, event: &PlayerEvent, cx: &mut Context<Self>) {
        match event {
            PlayerEvent::SpeakerOpened => {
                if !self.has_begun {
                    self.begin(cx);
                }
                let player = self.player.read(cx);
                let name = player
                    .speaker()
                    .map_or("nobody knows which", |speaker| &speaker.name);
                let buffer = match player.buffer_size() {
                    Some(frames) => format!("{frames} frames in a buffer"),
                    None => "nobody knows the size of its buffers".to_owned(),
                };
                self.note(&format!("the speaker is open: {name}, {buffer}"), cx);
            }
            PlayerEvent::SpeakerLost if !self.is_away => self.error("the speaker was lost", cx),
            // The host tells about the troubles.
            _ => {}
        }
    }

    fn on_host(&mut self, event: &HostEvent, cx: &mut Context<Self>) {
        match event {
            HostEvent::LibraryOpened => self.library_opened(cx),
            HostEvent::LibraryNotOpened => self.error("the library does not open", cx),
            HostEvent::Started => {
                let started = {
                    let mut report = self.report.borrow_mut();
                    report.started += 1;
                    report.started
                };
                self.note(&format!("song {started} starts"), cx);
                self.fill_queue(cx);
            }
            HostEvent::Ended => {
                self.report.borrow_mut().ended += 1;
                self.host.update(cx, Host::sing_next);
            }
            HostEvent::Failed { trouble, .. } => self.failed(*trouble, cx),
            HostEvent::News(news) => self.hear(news, cx),
            _ => {}
        }
    }

    fn hear(&self, news: &News, cx: &Context<Self>) {
        let is_good = matches!(news, News::ScanFinished(progress) if progress.skipped == 0);
        if !is_good {
            self.error(&format!("{news:?}"), cx);
        }
    }

    fn failed(&self, trouble: Trouble, cx: &Context<Self>) {
        if is_expected(trouble, self.is_away) {
            self.note("no speaker", cx);
        } else {
            self.error(&format!("{trouble:?}"), cx);
        }
    }

    fn library_opened(&mut self, cx: &mut Context<Self>) {
        let songs = self.host.read(cx).search("");
        self.songs = songs.iter().map(|song| song.path.clone()).collect();
        let louder = self.setup.volume.min(100) as i8 - 100;
        self.host
            .update(cx, |host, cx| host.change_volume(louder, cx));
        if let Some(id) = self.setup.microphone.clone() {
            self.microphone
                .update(cx, |microphone, cx| microphone.choose(Some(id), cx));
        }
        let files = vec![self.setup.sound_font.clone()];
        self.player.update(cx, |player, cx| {
            player.use_sound_font(files, Trouble::BadSoundFont, cx);
        });
    }

    fn begin(&mut self, cx: &mut Context<Self>) {
        self.has_begun = true;
        self.start = cx.background_executor().now();
        self.place = (Duration::ZERO, self.start);
        self.fill_queue(cx);
        let steps = schedule(self.setup.seed, self.setup.length);
        let start = self.start;
        self.actions = Some(cx.spawn(async move |this, cx| {
            for (at, action) in steps {
                let now = cx.background_executor().now();
                let wait = (start + at).saturating_duration_since(now);
                cx.background_executor().timer(wait).await;
                // Between two songs there is nothing to change, and nothing that waits for a speaker.
                while let Ok(false) = this.update(cx, |this, cx| this.can(action, cx)) {
                    cx.background_executor().timer(LOOK).await;
                }
                if this.update(cx, |this, cx| this.act(action, cx)).is_err() {
                    return;
                }
            }
        }));
    }

    /// The first song that is added starts at once.
    fn fill_queue(&mut self, cx: &mut Context<Self>) {
        for _ in self.host.read(cx).waiting().len()..WAITING {
            if let Some(song) = self.rng.choice(&self.songs) {
                self.host.update(cx, |host, cx| host.add(song, cx));
            }
        }
    }

    fn can(&self, action: Action, cx: &Context<Self>) -> bool {
        if action == Action::ChangeSongs {
            return self.changing.is_none() && self.awaited.is_none();
        }
        let ends_something = matches!(action, Action::Play | Action::PlugIn);
        ends_something || self.player.read(cx).song().is_some()
    }

    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        self.note(&format!("{action:?}"), cx);
        self.report.borrow_mut().done.insert(action.kind());
        self.place.1 = cx.background_executor().now();
        let player = &self.player;
        match action {
            Action::Back(times) => (0..times).for_each(|_| player.update(cx, Player::go_back)),
            Action::Forward(times) => {
                (0..times).for_each(|_| player.update(cx, Player::go_forward));
            }
            Action::Skip => self.host.update(cx, Host::skip),
            Action::Pause => {
                self.is_paused = true;
                player.update(cx, Player::pause);
            }
            Action::Play => {
                self.is_paused = false;
                player.update(cx, Player::play);
            }
            Action::Unplug => self.take_away(true),
            Action::PlugIn => self.give_back(cx),
            Action::ChangeSongs => self.change_songs(cx),
            Action::Key(_) | Action::Speed(_) | Action::ToggleGuide => {
                self.host.update(cx, |host, cx| {
                    host.change_song(|settings| tune(settings, action), cx)
                });
            }
        }
    }

    /// While the songs play on.
    fn change_songs(&mut self, cx: &mut Context<Self>) {
        self.has_new_songs = !self.has_new_songs;
        let (folder, count) = (self.setup.new_folder.clone(), self.setup.new_songs);
        let is_coming = self.has_new_songs;
        let changed = cx.background_spawn(async move {
            if is_coming {
                write_songs(&folder, count)
            } else {
                fs::remove_dir_all(&folder)
            }
        });
        self.changing = Some(cx.spawn(async move |this, cx| {
            let changed = changed.await;
            let _ = this.update(cx, |this, cx| this.songs_changed(changed, cx));
        }));
    }

    fn songs_changed(&mut self, changed: io::Result<()>, cx: &Context<Self>) {
        self.changing = None;
        if let Err(error) = changed {
            return self.error(&format!("the songs cannot be copied: {error}"), cx);
        }
        let new = if self.has_new_songs {
            self.setup.new_songs
        } else {
            0
        };
        self.awaited = Some((self.songs.len() + new, Instant::now()));
    }

    fn look_for_new_songs(&mut self, cx: &Context<Self>) {
        let Some((count, since)) = self.awaited else {
            return;
        };
        let found = self.host.read(cx).search("").len();
        if found == count {
            self.awaited = None;
            let time = since.elapsed();
            self.note(&format!("{count} songs are there after {time:.1?}"), cx);
        } else if since.elapsed() > FINDING {
            self.awaited = None;
            self.error(&format!("{found} songs are there and not {count}"), cx);
        }
    }

    fn give_back(&mut self, cx: &mut Context<Self>) {
        self.take_away(false);
        // Between two songs nothing waited for the speaker, so somebody has to start the next one.
        if self.host.read(cx).is_silent() {
            self.host.update(cx, Host::sing_next);
        }
        self.place.1 += OPENING;
    }

    fn take_away(&mut self, is_away: bool) {
        self.is_away = is_away;
        self.setup.speakers.take_away(is_away);
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        let time = self.time(cx);
        if !self.has_begun {
            if time > START {
                self.error("there is no sound", cx);
                self.is_over = true;
            }
            return;
        }
        self.look_at_song(cx);
        self.look_for_new_songs(cx);
        self.look_at_microphone(cx);
        let mut report = self.report.borrow_mut();
        let (dropouts, gaps) = self.setup.speakers.dropouts();
        report.count(time, dropouts, &gaps);
        let panics = (self.setup.panics)();
        if panics > self.panics {
            report.error(time, &format!("{} panics", panics - self.panics));
            self.panics = panics;
        }
        // Every minute, and more often when the run is too short for that.
        let pause = (self.setup.length / 12).min(Duration::from_secs(60));
        if time >= pause * report.memory.len() as u32 {
            report.measure(time, (self.setup.memory)());
        }
        // The folder is removed at the end, and nobody may still write to it.
        self.is_over = time >= self.setup.length && self.changing.is_none();
    }

    fn look_at_microphone(&self, cx: &Context<Self>) {
        if self.setup.microphone.is_some() && self.player.read(cx).wants_voice() {
            let is_listening = self.microphone.read(cx).is_listening();
            self.report.borrow_mut().listened(is_listening);
        }
    }

    fn look_at_song(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let position = self.player.update(cx, |player, _| player.place().position);
        let (before, since) = self.place;
        if position != before {
            self.place = (position, now);
        } else if self.is_paused || self.is_away {
            self.place.1 = now;
        } else if now.saturating_duration_since(since) >= PATIENCE {
            self.error("no song moves", cx);
            self.place.1 = now;
        }
    }
}

/// While the speaker is away, nobody can start a song.
fn is_expected(trouble: Trouble, is_away: bool) -> bool {
    is_away && trouble == Trouble::NoOutput
}

fn tune(settings: &mut SongSettings, action: Action) {
    match action {
        Action::Key(key) => settings.key = key,
        Action::Speed(speed) => settings.speed = speed,
        _ => settings.has_guide_melody = !settings.has_guide_melody,
    }
}

#[test]
fn only_a_missing_speaker_that_was_taken_away_is_expected() {
    assert!(is_expected(Trouble::NoOutput, true));
    assert!(!is_expected(Trouble::NoOutput, false));
    assert!(!is_expected(Trouble::BadSoundFont, true));
}
