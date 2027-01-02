//! What scripts do at the party. Each thing goes the way that its key goes, and this says whether it may: a person wins, and no
//! script does too much. docs/plugins.md has the numbers.

use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use gpui::{App, AppContext, Context, KeyDownEvent, Keystroke, Task};
use qaraoke_engine::{Key, Speed};
use qaraoke_library::{QueueEntry, Song as KnownSong, SongSettings};
use qaraoke_plugins::script::{Act, Found, FreeKey, Load, QueueAct, SongAct, TuneAct, Tuning, Why};

use super::{Chooser, MainWindow, on_open};
use crate::{
    log::Event,
    player::Player,
    scripts::{Queued, ScriptsEvent, Song},
    stage::Stage,
    words,
};

/// How long a script changes nothing of the kind that somebody has just changed.
const HANDS: Duration = Duration::from_secs(5);

/// What one script may do in a minute, and what it gets an answer to.
const MOST_IN_A_MINUTE: usize = 20;
/// The same for what it asks the network, which counts apart.
const MOST_LOADS_IN_A_MINUTE: usize = 60;
/// What one script can have on its way at the same time.
const MOST_LOADS: usize = 8;
const MINUTE: Duration = Duration::from_secs(60);

/// The songs of one script that can wait at the same time.
const MOST_SONGS: usize = 3;

/// The songs that one search gives to a script.
const MOST_FOUND: usize = 20;

/// The songs that it can still put into the queue after later searches.
const MOST_KNOWN: usize = 200;

/// The songs of the queue that a script hears of, and the letters in each of their texts.
const MOST_IN_QUEUE: usize = 50;
const MOST_LETTERS: usize = 100;

/// What somebody and a script can want to change at the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    /// Which songs wait, and in which order.
    Queue,
    /// Which song is on, and whether it goes on.
    Playing,
    Key,
    Speed,
    Place,
    Guide,
}

impl Kind {
    /// Searching, saying something, a sound and the network take nothing away from anybody.
    fn of(act: &Act) -> Option<Self> {
        match act {
            Act::Search(_) | Act::Say(_) | Act::Sound(_) | Act::Load(_) => None,
            Act::Queue(_) => Some(Self::Queue),
            Act::Song(act) => Some(Self::of_song(*act)),
        }
    }

    fn of_song(act: SongAct) -> Self {
        match act {
            SongAct::Pause(_) | SongAct::Next => Self::Playing,
            SongAct::Place(_) => Self::Place,
            SongAct::Tune(TuneAct::Key(_)) => Self::Key,
            SongAct::Tune(TuneAct::Speed(_)) => Self::Speed,
            SongAct::Tune(TuneAct::Guide(_)) => Self::Guide,
        }
    }
}

/// What one script has done. It is kept while the app runs, so that turning the script off and on gives it nothing new.
struct Helper {
    acted: Turns,
    /// Each request on its way has this too.
    loaded: Arc<Mutex<Turns>>,
    /// The songs that it found, each with the number that it has for that.
    known: VecDeque<(u64, PathBuf)>,
    last_number: u64,
    /// The entries of the queue that it has put there.
    added: Vec<u64>,
}

impl Default for Helper {
    fn default() -> Self {
        Self {
            acted: Turns::of(MOST_IN_A_MINUTE),
            loaded: Arc::new(Mutex::new(Turns::of(MOST_LOADS_IN_A_MINUTE))),
            known: VecDeque::new(),
            last_number: 0,
            added: Vec::new(),
        }
    }
}

/// How often something was done in the last minute.
struct Turns {
    most: usize,
    /// When.
    taken: VecDeque<Instant>,
    /// The script knows that it did too much.
    is_told: bool,
}

/// Whether a script may do one more thing.
#[derive(Debug, PartialEq, Eq)]
enum Turn {
    Free,
    /// The first one that is too much.
    TooMuch,
    /// It knows that already.
    Silent,
}

impl Turns {
    fn of(most: usize) -> Self {
        Self {
            most,
            taken: VecDeque::new(),
            is_told: false,
        }
    }

    /// What is refused for another reason counts too. Otherwise one that asks again and again would never stop.
    fn take(&mut self, now: Instant) -> Turn {
        // Another thread can have come first with a later time.
        self.taken
            .retain(|then| now.saturating_duration_since(*then) < MINUTE);
        if self.taken.len() < self.most {
            self.taken.push_back(now);
            self.is_told = false;
            Turn::Free
        } else if std::mem::replace(&mut self.is_told, true) {
            Turn::Silent
        } else {
            Turn::TooMuch
        }
    }
}

/// The same for what requests on their way share.
fn take_shared(turns: &Mutex<Turns>, now: Instant) -> Turn {
    let mut turns = turns.lock().unwrap_or_else(PoisonError::into_inner);
    turns.take(now)
}

impl Helper {
    fn take_turn(&mut self, act: &Act, now: Instant) -> Turn {
        match act {
            Act::Load(_) => take_shared(&self.loaded, now),
            _ => self.acted.take(now),
        }
    }

    /// The number by which it knows this song.
    fn number_of(&mut self, path: PathBuf) -> u64 {
        if let Some((number, _)) = self.known.iter().find(|(_, known)| *known == path) {
            return *number;
        }
        self.last_number += 1;
        self.known.push_back((self.last_number, path));
        if self.known.len() > MOST_KNOWN {
            self.known.pop_front();
        }
        self.last_number
    }

    fn path_of(&self, number: u64) -> Option<PathBuf> {
        let mut known = self.known.iter();
        let (_, path) = known.find(|(known, _)| *known == number)?;
        Some(path.clone())
    }
}

/// What the window remembers of what people and scripts did.
#[derive(Default)]
pub(super) struct Acts {
    /// When somebody did something of each kind last.
    by_hand: HashMap<Kind, Instant>,
    /// By the hash of the package.
    helpers: HashMap<String, Helper>,
    /// What the scripts look for, each with the hash of who does.
    searches: VecDeque<(String, String)>,
    /// The entry of the last song whose start the scripts have heard.
    pub(super) told: Option<u64>,
    searching: Option<Task<()>>,
}

impl Acts {
    fn is_free(&self, kind: Kind, now: Instant) -> bool {
        let last = self.by_hand.get(&kind);
        last.is_none_or(|last| now - *last >= HANDS)
    }

    /// The hash of the script that has put this entry into the queue.
    fn who_added(&self, id: u64) -> Option<String> {
        let mut helpers = self.helpers.iter();
        let (hash, _) = helpers.find(|(_, helper)| helper.added.contains(&id))?;
        Some(hash.clone())
    }
}

/// Does this, and remembers that somebody did it by hand.
pub(super) fn by_hand(
    kinds: &'static [Kind],
    act: impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static,
) -> impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static {
    move |this, cx| {
        this.touched_by_hand(kinds, cx);
        act(this, cx);
    }
}

/// What the scripts hear of the party.
impl MainWindow {
    pub(super) fn touched_by_hand(&mut self, kinds: &[Kind], cx: &App) {
        let now = cx.background_executor().now();
        let all = kinds.iter().map(|kind| (*kind, now));
        self.acts.by_hand.extend(all);
    }

    pub(super) fn begin_scripts(&mut self, cx: &mut Context<Self>) {
        let Some(on) = self.player.read(cx).song() else {
            // untested: a song that has started is there
            return;
        };
        let song = Song {
            title: on.title.clone(),
            artist: on.artist.clone().unwrap_or_default(),
            length: on.length,
            singer: self
                .host
                .read(cx)
                .singer_on()
                .unwrap_or_default()
                .to_owned(),
        };
        let tuning = self.tuning(cx);
        self.acts.told = self.entry_on(cx);
        self.scripts
            .update(cx, |scripts, cx| scripts.begin_song(song, tuning, cx));
    }

    fn entry_on(&self, cx: &App) -> Option<u64> {
        self.host.read(cx).entry_on().map(|entry| entry.id)
    }

    fn tuning(&self, cx: &App) -> Tuning {
        let settings = self.host.read(cx).song_settings().unwrap_or_default();
        Tuning {
            key: Key::new(settings.key).semitones(),
            speed: Speed::new(settings.speed).percent(),
            guide: settings.has_guide_melody && self.has_guide(&settings, cx),
        }
    }

    fn has_guide(&self, settings: &SongSettings, cx: &App) -> bool {
        let song = self.player.read(cx).song();
        song.is_some_and(|song| song.guide_channel(settings).is_some())
    }

    /// Tells the scripts how the song is played now.
    pub(super) fn tell_playing(&self, cx: &mut Context<Self>) {
        // The player, and then the host, may have the next one already. The scripts have not heard that the one before is over.
        let is_next_there = self.host.read(cx).opening_title().is_some();
        if is_next_there || self.entry_on(cx) != self.acts.told {
            return;
        }
        let (tuning, is_playing) = (self.tuning(cx), self.player.read(cx).wants_voice());
        self.scripts.update(cx, |scripts, cx| {
            scripts.set_playing(tuning, is_playing, cx);
        });
    }

    /// Tells the scripts which songs wait.
    pub(super) fn tell_queue(&self, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        let waiting = host.waiting();
        let queued = |entry: &QueueEntry| {
            let artist = host
                .song(&entry.path)
                .and_then(|song| song.artist.as_deref());
            Queued {
                id: entry.id,
                title: short(&host.title(&entry.path)),
                artist: short(artist.unwrap_or_default()),
                singer: short(entry.singer.as_deref().unwrap_or_default()),
                by: self.acts.who_added(entry.id),
            }
        };
        let count = waiting.len();
        let first = waiting.iter().take(MOST_IN_QUEUE).map(queued).collect();
        self.scripts
            .update(cx, |scripts, cx| scripts.set_queue(first, count, cx));
    }

    /// Tells the scripts when the key is one of those that are free for them.
    pub(super) fn press_free_key(&mut self, event: &KeyDownEvent, cx: &App) {
        let Keystroke { key, modifiers, .. } = &event.keystroke;
        let key = FreeKey::named(key).filter(|_| !modifiers.modified());
        if let Some(key) = key
            && !self.held_key.is_repeat(event)
            // Nobody would see what it does.
            && !self.countdown.read(cx).holds_song()
        {
            self.scripts.read(cx).press(key, cx);
        }
    }

    pub(super) fn on_scripts(&mut self, event: &ScriptsEvent, cx: &mut Context<Self>) {
        match event {
            ScriptsEvent::Stopped { sentence, kind } => {
                (self.system.log)(Event::ScriptStopped(kind));
                let says = |stage: &mut Stage, cx: &mut Context<Stage>| {
                    stage.show_sentence(sentence.clone(), cx);
                };
                on_open(&self.stage, says, cx);
            }
            ScriptsEvent::Wants { hash, acts } => self.act_for(hash, acts, cx),
            // These are for the plugins.
            ScriptsEvent::Remembers { .. } | ScriptsEvent::Left { .. } => {}
        }
    }

    /// The song and the queue are without the name first, so that no script hears it again when it begins anew.
    pub(super) fn forget_name(&mut self, name: &str, cx: &mut Context<Self>) {
        self.change_stage(cx);
        self.tell_queue(cx);
        self.plugins
            .update(cx, |plugins, cx| plugins.forget_name(name, cx));
    }

    /// What the microphone hears now.
    pub(super) fn tell_voice(&self, note: Option<f32>, cx: &mut Context<Self>) {
        // The last notes may come when it has just closed.
        let loud = self.microphone.read(cx).level().unwrap_or_default();
        self.scripts
            .update(cx, |scripts, cx| scripts.hear_voice(loud, note, cx));
    }
}

/// A text of a song, which comes from a file and can be as long as that.
fn short(text: &str) -> String {
    text.chars().take(MOST_LETTERS).collect()
}

type Done = Result<(), Why>;

/// What the scripts do.
impl MainWindow {
    pub(super) fn act_for(&mut self, hash: &str, acts: &[Act], cx: &mut Context<Self>) {
        for act in acts {
            let now = cx.background_executor().now();
            let helper = self.acts.helpers.entry(hash.to_owned()).or_default();
            let done = match helper.take_turn(act, now) {
                Turn::Free => self.act(hash, act, now, cx),
                Turn::TooMuch => {
                    (self.system.log)(Event::ScriptTooBusy(act.name()));
                    Err(Why::Many)
                }
                // Something else in the same answer may still be done.
                Turn::Silent => continue,
            };
            if let Err(why) = done {
                let scripts = self.scripts.read(cx);
                scripts.refuse(hash, act, why, cx);
            }
        }
    }

    fn act(&mut self, hash: &str, act: &Act, now: Instant, cx: &mut Context<Self>) -> Done {
        if Kind::of(act).is_some_and(|kind| !self.acts.is_free(kind, now)) {
            return Err(Why::Person);
        }
        match act {
            Act::Search(text) => {
                let search = (hash.to_owned(), text.clone());
                self.acts.searches.push_back(search);
                self.search_next(cx);
                Ok(())
            }
            Act::Queue(act) => self.act_on_queue(hash, *act, now, cx),
            Act::Song(act) => self.act_on_song(*act, cx),
            Act::Say(text) => self.say_for(hash, text, cx),
            Act::Sound(place) => self.play_for(hash, *place, cx),
            Act::Load(load) => self.load_for(hash, load, cx),
        }
    }

    /// Each time that a server sends the request on counts as another one. One that was stopped still takes its place until its
    /// thread is gone, so that turning a script off and on gives it no more of them.
    fn load_for(&mut self, hash: &str, load: &Load, cx: &mut Context<Self>) -> Done {
        let helper = self.acts.helpers.entry(hash.to_owned()).or_default();
        // The one that is counted here is the helper itself.
        if Arc::strong_count(&helper.loaded) > MOST_LOADS {
            return Err(Why::Many);
        }
        let (turns, clock) = (helper.loaded.clone(), cx.background_executor().clone());
        let may_go_on = move || take_shared(&turns, clock.now()) == Turn::Free;
        self.scripts
            .update(cx, |scripts, cx| scripts.load(hash, load, may_go_on, cx))
    }

    /// A search goes through all songs, so it goes elsewhere, one after the other.
    fn search_next(&mut self, cx: &mut Context<Self>) {
        if self.acts.searching.is_some() {
            return;
        }
        let Some((hash, text)) = self.acts.searches.pop_front() else {
            return;
        };
        let songs = self.host.read(cx).songs();
        let found = cx.background_spawn(async move {
            let found = songs.search(&text, MOST_FOUND);
            (text, found)
        });
        self.acts.searching = Some(cx.spawn(async move |this, cx| {
            let (text, found) = found.await;
            let _ = this.update(cx, |this, cx| {
                this.acts.searching = None;
                this.give_found(&hash, text, &found, cx);
                this.search_next(cx);
            });
        }));
    }

    fn give_found(
        &mut self,
        hash: &str,
        search: String,
        found: &[Arc<KnownSong>],
        cx: &mut Context<Self>,
    ) {
        let helper = self.acts.helpers.entry(hash.to_owned()).or_default();
        let found = found.iter().map(|song| Found {
            song: helper.number_of(song.path.clone()),
            title: short(&song.title),
            artist: short(song.artist.as_deref().unwrap_or_default()),
        });
        let found = found.collect();
        let scripts = self.scripts.read(cx);
        scripts.give_found(hash, search, found, cx);
    }

    fn act_on_queue(
        &mut self,
        hash: &str,
        act: QueueAct,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Done {
        match act {
            QueueAct::Add(number) => self.add_for(hash, number, now, cx),
            QueueAct::Move { id, to } => {
                let place = self.place_of(hash, id, cx).ok_or(Why::Gone)?;
                // The last place is far enough, and a number that is too large would come out below zero.
                let to = to.min(self.host.read(cx).waiting().len());
                let by = to.cast_signed().saturating_sub_unsigned(place);
                self.host.update(cx, |host, cx| host.move_by(id, by, cx));
                Ok(())
            }
            QueueAct::Remove(id) => {
                self.place_of(hash, id, cx).ok_or(Why::Gone)?;
                self.host.update(cx, |host, cx| host.remove(id, cx));
                Ok(())
            }
        }
    }

    /// Where an entry of this script waits. Those of people and of other scripts are none of its business.
    fn place_of(&self, hash: &str, id: u64, cx: &App) -> Option<usize> {
        let helper = self.acts.helpers.get(hash)?;
        let mut waiting = self.host.read(cx).waiting().iter();
        let place = waiting.position(|entry| entry.id == id);
        place.filter(|_| helper.added.contains(&id))
    }

    fn add_for(&mut self, hash: &str, number: u64, now: Instant, cx: &mut Context<Self>) -> Done {
        let host = self.host.read(cx);
        // It would start at once.
        if host.is_silent() && !self.acts.is_free(Kind::Playing, now) {
            return Err(Why::Person);
        }
        if self.is_unattended(cx) {
            return Err(Why::Now);
        }
        let waiting = host.waiting();
        let helper = self.acts.helpers.entry(hash.to_owned()).or_default();
        helper
            .added
            .retain(|id| waiting.iter().any(|entry| entry.id == *id));
        if helper.added.len() >= MOST_SONGS {
            return Err(Why::Full);
        }
        let path = helper.path_of(number).ok_or(Why::Gone)?;
        // Like one from a phone, and without a name.
        let added = self.host.update(cx, |host, cx| host.add_for(&path, "", cx));
        helper.added.push(added.ok_or(Why::Gone)?);
        Ok(())
    }

    /// Nothing is on, and nobody was there and no song was on for long, as for a phone. Nobody wants to be woken by a script.
    fn is_unattended(&self, cx: &App) -> bool {
        self.host.read(cx).is_silent() && self.is_asleep(cx)
    }

    fn act_on_song(&mut self, act: SongAct, cx: &mut Context<Self>) -> Done {
        // As for a key: nobody sees the song then, or somebody works on another one.
        if self.countdown.read(cx).holds_song() || self.taps.is_some() {
            return Err(Why::Now);
        }
        let settings = self.host.read(cx).song_settings().ok_or(Why::Gone)?;
        match act {
            SongAct::Pause(true) => self.player.update(cx, Player::pause),
            SongAct::Place(to) => self.go(move |player, cx| player.go_to(to, cx), cx),
            SongAct::Tune(act) => return self.tune_for_script(act, &settings, cx),
            SongAct::Pause(false) => self.player.update(cx, Player::play),
            SongAct::Next => self.skip(Chooser::Guest, cx),
        }
        Ok(())
    }

    fn tune_for_script(
        &mut self,
        act: TuneAct,
        now: &SongSettings,
        cx: &mut Context<Self>,
    ) -> Done {
        match act {
            TuneAct::Key(to) => {
                let key = Key::new(to).semitones();
                self.change_song_once(|song| song.key = key, words::key(key), cx);
            }
            TuneAct::Speed(to) => {
                let speed = Speed::new(to).percent();
                self.change_song_once(|song| song.speed = speed, words::speed(speed), cx);
            }
            TuneAct::Guide(_) if !self.has_guide(now, cx) => return Err(Why::Gone),
            TuneAct::Guide(is_on) => {
                let change = |song: &mut SongSettings| song.has_guide_melody = is_on;
                self.change_song_once(change, words::guide(is_on), cx);
            }
        }
        Ok(())
    }

    fn change_song_once(
        &mut self,
        change: impl FnOnce(&mut SongSettings),
        says: words::Text<String>,
        cx: &mut Context<Self>,
    ) {
        self.host
            .update(cx, |host, cx| host.change_song_once(change, cx));
        self.show_value(says, cx);
    }

    /// With the name of its package, so that nobody takes it for a sentence of the app.
    fn say_for(&self, hash: &str, text: &str, cx: &mut Context<Self>) -> Done {
        let name = self.scripts.read(cx).name(hash).ok_or(Why::Gone)?;
        let has_song = self.player.read(cx).song().is_some();
        let stage = self.stage.as_ref().filter(|_| has_song).ok_or(Why::Gone)?;
        let says = words::script_says(&name, text);
        stage.update(cx, |stage, cx| stage.show_sentence(says, cx));
        Ok(())
    }

    fn play_for(&self, hash: &str, place: usize, cx: &mut Context<Self>) -> Done {
        if self.countdown.read(cx).holds_song() || self.is_unattended(cx) {
            return Err(Why::Now);
        }
        let sound = self.scripts.read(cx).sound(hash, place).ok_or(Why::Gone)?;
        self.player
            .update(cx, |player, _| player.play_sound(Some(sound)));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_does_twenty_things_in_any_minute() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut turns = Turns::of(MOST_IN_A_MINUTE);
        for second in 0..20 {
            assert_eq!(turns.take(at(second)), Turn::Free);
        }
        assert_eq!(turns.take(at(20)), Turn::TooMuch);
        // It hears that once, however often it asks.
        assert_eq!(turns.take(at(21)), Turn::Silent);
        assert_eq!(turns.take(at(59)), Turn::Silent);
        // The first one is a minute ago.
        assert_eq!(turns.take(at(60)), Turn::Free);
        assert_eq!(turns.take(at(60)), Turn::TooMuch);
        assert_eq!(turns.take(at(61)), Turn::Free);
    }

    #[test]
    fn a_song_keeps_its_number_until_many_others_were_found() {
        let mut helper = Helper::default();
        let path = |number: usize| PathBuf::from(number.to_string());
        let first = helper.number_of(path(0));
        assert_eq!(helper.number_of(path(0)), first);
        assert_eq!(helper.path_of(first), Some(path(0)));
        for number in 1..MOST_KNOWN {
            assert_ne!(helper.number_of(path(number)), first);
        }
        assert_eq!(helper.path_of(first), Some(path(0)));
        helper.number_of(path(MOST_KNOWN));
        assert_eq!(helper.path_of(first), None);
        assert_ne!(helper.number_of(path(0)), first);
    }
}
