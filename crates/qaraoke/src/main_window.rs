//! The window of the app: its screens, and what each key does on them.

mod acts;
mod held_key;
#[cfg(target_os = "macos")]
mod menu;
mod stage_window;
mod window_size;

use std::{
    any::Any,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    AnyView, AnyWindowHandle, App, Bounds, Context, Entity, ExternalPaths, FocusHandle, KeyBinding,
    KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, MouseMoveEvent, Pixels, Point, Render, Result,
    Subscription, Task, TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowHandle,
    WindowOptions, actions, div, prelude::*, px, size,
};

use jiff::{Timestamp, tz::TimeZone};
use qaraoke_engine::{Key, Speed};
use qaraoke_library::{SongList, SongSettings};
use qaraoke_plugins::script::Clock;

use crate::{
    background::Background,
    between_songs::Break,
    countdown::{self, Countdown},
    displays::Displays,
    host::{Host, HostEvent},
    idle::Idle,
    language::Language,
    log::{Event, Unfinished},
    making::{Found, Try, Trying},
    microphone::Microphone,
    microphones::Microphones,
    phones::{Network, Phones},
    picker::{NameFieldChanged, Picker, SongChosen, rows::listening},
    player::{Place, Player, PlayerEvent, Trouble},
    plugins::Plugins,
    report_page::ReportPage,
    score::{Score, Sung},
    score_page::{self, ScorePage},
    scripts::{self, Scripts},
    search_box::{Edited, Move, SearchBox, take_typing},
    settings_page::{
        AboutApp, BACKGROUND, COUNTDOWN, LANGUAGE, MOVING, OFF, Parts, ReportWanted, SettingsPage,
        THEME, UPDATES,
    },
    song_page::SongPage,
    speakers::Speakers,
    stage::Stage,
    summary::Summary,
    system::{System, VERSION, is_comma},
    tap_page::TapPage,
    theme::{self, Theme},
    title_bar,
    updates::{NoUpdates, Updater, Updates},
    words::{self, Text},
};
use acts::{Acts, Kind, by_hand};
use held_key::HeldKey;
use stage_window::StageWindow;
use window_size::WindowSize;

/// The setting with the path of the SoundFont that worked last.
const SOUND_FONT: &str = "sound_font";

/// What Linux knows the windows of the app by. `packaging/linux` has a file with this name, for the icon.
pub(crate) const APP_ID: &str = "dev.fourbite.qaraoke";

/// The setting with the version of the app that ran last.
const LAST_VERSION: &str = "version";

/// The setting with the codes of the crashes that the app has told about, so that it tells each one once.
const TOLD: &str = "told_problems";

/// How long a screen says what a key did that works everywhere.
const NOTICE: Duration = Duration::from_secs(3);

/// Rows for one press of Page Up or Page Down.
const PAGE: isize = 10;

/// A key together with the main modifier of the system.
macro_rules! command {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// On the other systems, Ctrl cannot take the place of both keys.
const FULL_SCREEN: &str = if cfg!(target_os = "macos") {
    "cmd-ctrl-f"
} else {
    "f11"
};

/// The key contexts of the screens.
const PICKER: &str = "Picker";
/// The picker while somebody types the name of a singer.
const NAME: &str = "Name";
const STAGE: &str = "Stage";
const SONG: &str = "Song";
const SETTINGS: &str = "Settings";
const REPORT: &str = "Report";
const BREAK: &str = "Break";
/// The score of a song when no other one waits.
const SCORE: &str = "Score";
const IDLE: &str = "Idle";
const SUMMARY: &str = "Summary";
const TAPS: &str = "Taps";

/// How long nobody touches the app before the idle screen comes.
const IDLE_AFTER: Duration = Duration::from_secs(60);

/// How long nobody touches the app before the song to guess goes, and everything stands still.
const REST_AFTER: Duration = Duration::from_secs(15 * 60);

/// How long nobody touches the app before a song from a phone may open its stage. The keys do something else there,
/// so it must not come under the hands of somebody who is looking for a song.
const HANDS_OFF: Duration = Duration::from_secs(10);

/// Percent for one press of the keys for the speed.
const SPEED_STEP: i8 = 5;

actions!(
    qaraoke,
    [
        SelectPrevious,
        SelectNext,
        SelectPageUp,
        SelectPageDown,
        SwitchList,
        SingNow,
        MoveUp,
        MoveDown,
        NameSinger,
        ToggleSkipped,
        ListAll,
        ListFavourites,
        ListLately,
        ListMost,
        ListNever,
        ListLongAgo,
        ToggleFullScreen,
        AddFolder,
        LeavePicker,
        LeaveStage,
        Play,
        KeyUp,
        KeyDown,
        Back,
        Forward,
        Slower,
        Faster,
        OpenSongPage,
        LeaveSongPage,
        SelectPreviousChoice,
        SelectNextChoice,
        UseChoice,
        Less,
        More,
        LeaveSettings,
        LeaveReport,
        LeaveSummary,
        LeaveTaps,
        ChooseMusic,
        LeaveScore,
        WriteNothing,
        CursorLeft,
        CursorRight,
        CursorStart,
        CursorEnd,
        SelectLeft,
        SelectRight,
        SelectStart,
        SelectEnd,
        SelectAll,
        DeleteBack,
        DeleteForward,
        Copy,
        Cut,
        Paste
    ]
);

/// None of these is a plain letter, so they are the same with a Thai and an English layout.
fn bind_keys(cx: &mut App) {
    let on = Some(PICKER);
    let typing = Some("Picker || Name");
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, typing),
        KeyBinding::new("down", SelectNext, typing),
        KeyBinding::new("pageup", SelectPageUp, on),
        KeyBinding::new("pagedown", SelectPageDown, on),
        KeyBinding::new("tab", SwitchList, on),
        KeyBinding::new("escape", LeavePicker, typing),
        KeyBinding::new("left", CursorLeft, typing),
        KeyBinding::new("right", CursorRight, typing),
        KeyBinding::new("home", CursorStart, typing),
        KeyBinding::new("end", CursorEnd, typing),
        KeyBinding::new("shift-left", SelectLeft, typing),
        KeyBinding::new("shift-right", SelectRight, typing),
        KeyBinding::new("shift-home", SelectStart, typing),
        KeyBinding::new("shift-end", SelectEnd, typing),
        KeyBinding::new("backspace", DeleteBack, typing),
        KeyBinding::new("shift-backspace", DeleteBack, typing),
        KeyBinding::new("delete", DeleteForward, typing),
        KeyBinding::new("escape", LeaveStage, Some(STAGE)),
        KeyBinding::new("enter", Play, Some(STAGE)),
        KeyBinding::new("up", KeyUp, Some(STAGE)),
        KeyBinding::new("down", KeyDown, Some(STAGE)),
        KeyBinding::new("left", Back, Some(STAGE)),
        KeyBinding::new("right", Forward, Some(STAGE)),
        KeyBinding::new("shift-left", Slower, Some(STAGE)),
        KeyBinding::new("shift-right", Faster, Some(STAGE)),
        KeyBinding::new(command!("i"), OpenSongPage, Some(STAGE)),
        KeyBinding::new("up", SelectPreviousChoice, Some(SONG)),
        KeyBinding::new("down", SelectNextChoice, Some(SONG)),
        KeyBinding::new("enter", UseChoice, Some(SONG)),
        KeyBinding::new("escape", LeaveSongPage, Some(SONG)),
        KeyBinding::new(command!("i"), LeaveSongPage, Some(SONG)),
        KeyBinding::new("up", SelectPreviousChoice, Some(SETTINGS)),
        KeyBinding::new("down", SelectNextChoice, Some(SETTINGS)),
        KeyBinding::new("escape", LeaveSettings, Some(SETTINGS)),
        KeyBinding::new("up", SelectPreviousChoice, Some(REPORT)),
        KeyBinding::new("down", SelectNextChoice, Some(REPORT)),
        KeyBinding::new("escape", LeaveReport, Some(REPORT)),
        KeyBinding::new("escape", LeaveSummary, Some(SUMMARY)),
        KeyBinding::new("up", SelectPreviousChoice, Some(TAPS)),
        KeyBinding::new("down", SelectNextChoice, Some(TAPS)),
        KeyBinding::new("left", Less, Some(TAPS)),
        KeyBinding::new("right", More, Some(TAPS)),
        KeyBinding::new("escape", LeaveTaps, Some(TAPS)),
        KeyBinding::new(command!("o"), ChooseMusic, Some(TAPS)),
        KeyBinding::new(command!("v"), Paste, Some(TAPS)),
        KeyBinding::new("enter", Play, Some(BREAK)),
        KeyBinding::new("escape", LeaveStage, Some(BREAK)),
        KeyBinding::new("escape", LeaveScore, Some(SCORE)),
        // These would write something into the search.
        KeyBinding::new("tab", WriteNothing, Some(SCORE)),
        KeyBinding::new("tab", WriteNothing, Some(BREAK)),
        KeyBinding::new("space", WriteNothing, Some(IDLE)),
        KeyBinding::new("tab", WriteNothing, Some(IDLE)),
        KeyBinding::new("tab", WriteNothing, Some(NAME)),
        KeyBinding::new("escape", WriteNothing, Some(IDLE)),
        KeyBinding::new("space", WriteNothing, Some(SUMMARY)),
        KeyBinding::new("tab", WriteNothing, Some(SUMMARY)),
        KeyBinding::new(FULL_SCREEN, ToggleFullScreen, None),
        KeyBinding::new(command!("enter"), SingNow, on),
        KeyBinding::new(command!("up"), MoveUp, on),
        KeyBinding::new(command!("down"), MoveDown, on),
        KeyBinding::new(command!("n"), NameSinger, on),
        KeyBinding::new(command!("e"), ToggleSkipped, on),
        KeyBinding::new(command!("1"), ListAll, on),
        KeyBinding::new(command!("2"), ListFavourites, on),
        KeyBinding::new(command!("3"), ListLately, on),
        KeyBinding::new(command!("4"), ListMost, on),
        KeyBinding::new(command!("5"), ListNever, on),
        KeyBinding::new(command!("6"), ListLongAgo, on),
        KeyBinding::new(command!("o"), AddFolder, on),
        KeyBinding::new(command!("a"), SelectAll, typing),
        KeyBinding::new(command!("c"), Copy, typing),
        KeyBinding::new(command!("x"), Cut, typing),
        KeyBinding::new(command!("v"), Paste, typing),
    ]);
    // Windows names a key for a number by what it writes: here on the two Thai layouts, Kedmanee and Pattachote. Linux
    // does that when it is no letter, such as the `/` and `-` of Kedmanee.
    #[cfg(not(target_os = "macos"))]
    for [all, favourites, lately, most, never, long_ago] in [
        ["ctrl-ๅ", "ctrl-/", "ctrl--", "ctrl-ภ", "ctrl-ถ", "ctrl-ุ"],
        ["ctrl-=", "ctrl-๒", "ctrl-๓", "ctrl-๔", "ctrl-๕", "ctrl-ู"],
    ] {
        cx.bind_keys([
            KeyBinding::new(all, ListAll, on),
            KeyBinding::new(favourites, ListFavourites, on),
            KeyBinding::new(lately, ListLately, on),
            KeyBinding::new(most, ListMost, on),
            KeyBinding::new(never, ListNever, on),
            KeyBinding::new(long_ago, ListLongAgo, on),
        ]);
    }
}

/// A key that takes a song out of the queue, or turns something on and off. An action does not know that
/// its key is held down, and then a queue would be empty in a second. So these are no actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OncePressed {
    Skip,
    Remove,
    Toggle(Page),
    TryCountdown,
    MoveLyrics,
    TogglePlugins,
    OpenNews,
    ChangeCode,
}

/// What opens on top of the screens, and closes with the same key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Settings,
    Report,
    Summary,
    Taps,
}

impl OncePressed {
    const KEYS: [(&str, Self); 6] = [
        ("right", Self::Skip),
        ("backspace", Self::Remove),
        ("t", Self::TryCountdown),
        ("r", Self::Toggle(Page::Report)),
        ("u", Self::OpenNews),
        ("k", Self::Toggle(Page::Taps)),
    ];

    /// Without Shift, these keys look for something and save it in other apps.
    const KEYS_WITH_SHIFT: [(&str, Self); 4] = [
        ("f", Self::MoveLyrics),
        ("s", Self::Toggle(Page::Summary)),
        ("p", Self::ChangeCode),
        ("x", Self::TogglePlugins),
    ];

    fn new(event: &KeyDownEvent, cx: &App) -> Option<Self> {
        let key = event.keystroke.key.as_str();
        let main = Modifiers::secondary_key(cx);
        let shifted = Modifiers {
            shift: true,
            ..main
        };
        let find =
            |keys: &[(&str, Self)]| keys.iter().find(|(name, _)| *name == key).map(|it| it.1);
        match event.keystroke.modifiers {
            it if it == shifted => find(&Self::KEYS_WITH_SHIFT),
            it if it == main && is_comma(key) => Some(Self::Toggle(Page::Settings)),
            it if it == main => find(&Self::KEYS),
            _ => None,
        }
    }
}

pub struct MainWindow {
    focus: FocusHandle,
    search: Entity<SearchBox>,
    host: Entity<Host>,
    picker: Entity<Picker>,
    player: Entity<Player>,
    microphone: Entity<Microphone>,
    score: Entity<Score>,
    /// The stage of the song that is on, or of the next one while it opens.
    stage: Option<Entity<Stage>>,
    /// Made again each time it opens, and gone with its song.
    song_page: Option<Entity<SongPage>>,
    /// Takes the place of the stage until the next song is on.
    between_songs: Option<Entity<Break>>,
    /// In the place of the break or the stage for the first seconds after a song, with the clock that ends it.
    score_page: Option<(Entity<ScorePage>, Task<()>)>,
    screen: Screen,
    first_window: AnyWindowHandle,
    displays: Entity<Displays>,
    /// The picture behind the lyrics.
    background: Entity<Background>,
    /// Has the lyrics while they are on another display.
    stage_window: Option<StageWindow>,
    /// The clock on the other display while there is nothing to sing. The idle screen is the same one.
    invitation: Option<Entity<Idle>>,
    /// On top of the picker while nobody touches the app. Made again each time it comes.
    idle: Option<Entity<Idle>>,
    /// The song that the idle screen offered when it went, for the key that made it go.
    offered: Option<Offered>,
    /// When somebody was there last.
    touched_at: Instant,
    /// When somebody was there or a song was on last.
    busy_at: Instant,
    /// Somebody asked for a song from a phone while everything rested. It waits for an Enter on the idle screen.
    has_wish: bool,
    /// Waits for the idle screen, while no song is on and none waits.
    idling: Option<Task<()>>,
    mouse: Option<Point<Pixels>>,
    held_key: HeldKey,
    window_size: WindowSize,
    /// On top of the screen, which is the same when they close. Made again each time they open.
    settings: Option<Entity<SettingsPage>>,
    /// On top of the settings too, because they lead to it.
    report: Option<Entity<ReportPage>>,
    /// The last run did not end normally, and nobody was told yet.
    unfinished: Option<Unfinished>,
    /// The same for the last night. The settings can be on top of it.
    summary: Option<Entity<Summary>>,
    /// Somebody puts words on a MIDI file. The other pages can be on top of it.
    taps: Option<Entity<TapPage>>,
    /// A song from a phone is the next one, and starts when that page is closed.
    guest_after_taps: bool,
    /// Who chose the song that opens its stage when it starts. `None` when somebody types since then.
    awaits_stage: Option<Chooser>,
    countdown: Entity<Countdown>,
    updater: Entity<Updater>,
    phones: Entity<Phones>,
    plugins: Entity<Plugins>,
    scripts: Entity<Scripts>,
    /// What somebody makes, until the library is open.
    to_try: Option<Try>,
    trying: Option<Entity<Trying>>,
    acts: Acts,
    /// What a key did that works on every screen, with the clock that ends it.
    notice: Option<(Text<String>, Task<()>)>,
    system: System,
    licenses: Option<PathBuf>,
    logs: Option<PathBuf>,
    /// Keeps the display on while there is something to see without touching the computer.
    display: Option<Box<dyn Any>>,
    /// Waits for what the system says about motion.
    motion: Task<()>,
    _subscriptions: [Subscription; 19],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Picker,
    Stage,
}

/// What the app needs to know at its start.
pub struct Start {
    /// The folder for the library.
    pub data_folder: PathBuf,
    /// Another SoundFont than last time.
    pub sound_font: Option<PathBuf>,
    /// The one inside the app, when it runs from a bundle.
    pub bundled_sound_font: Option<PathBuf>,
    /// The folder with the licenses of what is in the app, when it runs from a bundle.
    pub licenses: Option<PathBuf>,
    /// The folder with the log, when there is a place for one.
    pub logs: Option<PathBuf>,
    /// How the last run ended, when that was not normal.
    pub unfinished: Option<Unfinished>,
    pub speakers: Arc<dyn Speakers>,
    pub microphones: Arc<dyn Microphones>,
    /// Why not, for an app that cannot be replaced.
    pub updates: Result<Arc<dyn Updates>, NoUpdates>,
    /// Where phones are.
    pub network: Arc<dyn Network>,
    pub system: System,
    /// Somebody makes a package, which is shown instead of those in the library.
    pub trying: Option<Try>,
}

impl MainWindow {
    pub fn new(start: Start, window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        // Until the library is open and knows whether somebody chose another one.
        start.system.language.show(cx);
        #[cfg(target_os = "macos")]
        menu::set(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let search = cx.new(|_| SearchBox::new(focus.clone(), words::SEARCH));
        let player = cx.new(|cx| Player::new(start.speakers, cx));
        let system = start.system;
        let clock = system.clock.clone();
        // Without a time zone there is still a time.
        let now = move || {
            let utc = || Timestamp::now().to_zoned_datetime(TimeZone::UTC);
            clock().unwrap_or_else(utc)
        };
        let data_folder = start.data_folder;
        let is_careful = start.unfinished.is_some();
        let host = cx.new(|cx| {
            Host::new(
                data_folder.clone(),
                player.clone(),
                Rc::new(now),
                is_careful,
                cx,
            )
        });
        // After the library, so that the app saves that first when it ends.
        let background = cx.new(|cx| Background::new(&data_folder, cx));
        let microphone =
            cx.new(|cx| Microphone::new(start.microphones, host.clone(), player.clone(), cx));
        let score = {
            let microphone = microphone.clone();
            cx.new(|cx| Score::new(host.clone(), player.clone(), microphone, cx))
        };
        let picker = cx.new(|cx| Picker::new(host.clone(), search.clone(), player.clone(), cx));

        let display = window.display(cx).map(|display| display.id());
        let displays = cx.new(|cx| Displays::new(host.clone(), system.about_display, display, cx));
        let clock = system.clock.clone();
        let countdown = cx.new(|cx| Countdown::new(move || clock(), cx));
        let scripts = cx.new(|cx| Scripts::new(Clock::default(), scripts::seed(), cx));
        let phones = cx.new(|cx| Phones::new(host.clone(), scripts.clone(), start.network, cx));
        let plugins = {
            let (host, player, scripts) = (host.clone(), player.clone(), scripts.clone());
            cx.new(|cx| Plugins::new(&data_folder, host, player, scripts, &countdown, cx))
        };
        if start.trying.is_some() {
            scripts.update(cx, |scripts, _| scripts.begin_trying());
            plugins.update(cx, |plugins, _| plugins.begin_trying());
        }
        let updater = cx.new(|cx| Updater::new(start.updates, system.log.clone(), cx));

        let (chosen, bundled) = (start.sound_font, start.bundled_sound_font);
        let not_kept = bundled.clone();
        let this = cx.weak_entity();
        let subscriptions = [
            // Someone types on the stage: the song goes on, and the text is in the search already.
            cx.subscribe(&search, |this, _, _: &Edited, cx| {
                this.touched(cx);
                this.awaits_stage = None;
                this.close_report(cx);
                this.close_settings(cx);
                this.summary = None;
                this.show(Screen::Picker, cx);
            }),
            cx.subscribe(&player, move |this, _, event, cx| match event {
                // The app can be in another place next time, and finds its own file again by itself.
                PlayerEvent::SoundFontOpened(path) if Some(path) != not_kept.as_ref() => {
                    this.keep_sound_font(path, cx);
                }
                PlayerEvent::SpeakerOpened => {
                    let frames = this.player.read(cx).buffer_size();
                    (this.system.log)(Event::SpeakerOpened(frames));
                    this.name_speaker(cx);
                }
                // The host tells the other troubles. This one ends no song.
                PlayerEvent::SpeakerLost => {
                    (this.system.log)(Event::Trouble(Trouble::OutputLost));
                }
                _ => {}
            }),
            cx.subscribe(&host, move |this, _, event, cx| {
                if let HostEvent::LibraryOpened = event {
                    this.open_sound_font(chosen.as_ref(), bundled.as_ref(), cx);
                }
                this.on_host(event, cx);
            }),
            cx.subscribe(&picker, |this, _, _: &SongChosen, _| {
                this.awaits_stage = Some(Chooser::Host)
            }),
            // The window of the lyrics has the same keys.
            cx.subscribe(&picker, |_, _, _: &NameFieldChanged, cx| cx.notify()),
            cx.subscribe(&scripts, |this, _, event, cx| this.on_scripts(event, cx)),
            cx.subscribe(&score, |this, _, Sung(note), cx| this.tell_voice(*note, cx)),
            cx.observe(&host, |this, _, cx| this.follow_host(cx)),
            cx.observe(&displays, |this, _, cx| this.place_lyrics(cx)),
            // Its sign is in both windows.
            cx.observe(&microphone, |_, _, cx| cx.notify()),
            cx.observe_window_display(window, |this, window, cx| {
                let display = window.display(cx).map(|display| display.id());
                this.displays.update(cx, |displays, cx| {
                    displays.first_window_moved(display, cx);
                });
            }),
            cx.observe_window_bounds(window, Self::follow_window_size),
            cx.observe_self(Self::follow_itself),
            cx.on_release(stage_window::end),
            // Before the key does anything, and whether it does or not.
            cx.intercept_keystrokes(move |event, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.held_key.press(&event.keystroke);
                    this.touched(cx);
                });
            }),
            cx.observe(&countdown, |this, _, cx| this.follow_countdown(cx)),
            // A picture can be ready when the settings are closed.
            cx.observe(&background, |this, _, cx| this.keep_background(cx)),
            // Somebody may come back from copying songs.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    // Or from the settings of the system.
                    this.follow_motion(cx);
                    this.host.update(cx, |host, cx| host.look_everywhere(cx));
                } else {
                    this.held_key.forget();
                    this.pause_taps(cx);
                }
            }),
            cx.observe(&player, |this, _, cx| {
                this.tell_playing(cx);
                this.keep_display_on(cx);
                this.tell_trouble(cx);
                // The picker says what to do. The clock would hide that.
                if this.player.read(cx).trouble().is_some() {
                    this.leave_idle(cx);
                }
            }),
        ];
        let mut this = Self {
            focus,
            search,
            host,
            picker,
            player,
            microphone,
            score,
            stage: None,
            song_page: None,
            between_songs: None,
            score_page: None,
            screen: Screen::Picker,
            first_window: window.window_handle(),
            displays,
            background,
            stage_window: None,
            invitation: None,
            idle: None,
            offered: None,
            touched_at: cx.background_executor().now(),
            busy_at: cx.background_executor().now(),
            has_wish: false,
            idling: None,
            mouse: None,
            held_key: HeldKey::new(cx),
            window_size: WindowSize::new(window, cx),
            settings: None,
            report: None,
            unfinished: start.unfinished,
            summary: None,
            taps: None,
            guest_after_taps: false,
            awaits_stage: None,
            countdown,
            updater,
            phones,
            plugins,
            scripts,
            to_try: start.trying,
            trying: None,
            acts: Acts::default(),
            notice: None,
            system,
            licenses: start.licenses,
            logs: start.logs,
            display: None,
            motion: Task::ready(()),
            _subscriptions: subscriptions,
        };
        // The app may be opened in the last ten seconds.
        this.follow_countdown(cx);
        this
    }

    /// Whether the songs are there. The picker can be used from then on.
    pub fn has_library(&self, cx: &App) -> bool {
        self.host.read(cx).has_library()
    }

    fn follow_window_size(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(size) = self.window_size.follow(window) {
            // GPUI is still busy with the end of full screen, and would set the large size once more after this.
            let resize = cx.spawn_in(window, async move |_, cx| {
                let _ = cx.update(|window, _| window.resize(size));
            });
            resize.detach();
        }
    }

    fn follow_countdown(&mut self, cx: &mut Context<Self>) {
        self.follow_motion(cx);
        let holds = self.countdown.read(cx).holds_song();
        self.player.update(cx, |player, cx| player.hold(holds, cx));
        self.keep_display_on(cx);
    }

    /// GPUI does not ask the system itself. The last answer counts until the next one comes, and a new question
    /// ends the one before, so that they do not pile up when the system never answers.
    fn follow_motion(&mut self, cx: &mut Context<Self>) {
        let answer = (self.system.reduces_motion)(cx);
        self.motion = cx.spawn(async move |_, cx| {
            let reduces_motion = answer.await;
            cx.update(|cx| cx.set_reduce_motion(reduces_motion));
        });
    }

    fn restore_background(&self, cx: &mut Context<Self>) {
        if self.host.read(cx).setting(BACKGROUND) == Some(MOVING) {
            self.background
                .update(cx, |background, cx| background.set_moving(true, cx));
        }
    }

    fn keep_background(&self, cx: &mut Context<Self>) {
        let value = if self.background.read(cx).keeps_moving(cx) {
            MOVING
        } else {
            "still"
        };
        let host = self.host.read(cx);
        if host.setting(BACKGROUND).unwrap_or("still") != value {
            self.host
                .update(cx, |host, _| host.set_setting(BACKGROUND, value));
        }
    }

    fn keep_display_on(&mut self, cx: &mut Context<Self>) {
        let player = self.player.read(cx);
        // A song that waits for a speaker may wait all night.
        let is_singing = player.is_playing() && player.trouble().is_none();
        let between_songs = self.between_songs.as_ref();
        let counts_down = between_songs.is_some_and(|it| !it.read(cx).is_waiting());
        let is_guessing = self.idle.as_ref().is_some_and(|it| it.read(cx).is_played());
        let is_watched =
            self.countdown.read(cx).is_shown() || is_singing || counts_down || is_guessing;
        if !is_watched {
            self.display = None;
        } else if self.display.is_none() {
            self.display = Some((self.system.keep_display_on)());
        }
    }

    /// A path that is not text cannot be kept, and has to be given again next time.
    fn keep_sound_font(&self, path: &Path, cx: &mut Context<Self>) {
        if let Some(path) = path.to_str() {
            self.host
                .update(cx, |host, _| host.set_setting(SOUND_FONT, path));
        }
    }

    /// A file that somebody asked for just now is the only one that is tried, so that they hear about
    /// it when it does not work. The one from last time may be on a drive that is not connected, and
    /// then the sounds of the app take its place.
    fn open_sound_font(
        &self,
        chosen: Option<&PathBuf>,
        bundled: Option<&PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let (files, trouble) = match (chosen, bundled) {
            (Some(chosen), _) => (vec![chosen.clone()], Trouble::BadSoundFont),
            (None, bundled) => {
                let last = self.host.read(cx).setting(SOUND_FONT).map(PathBuf::from);
                let trouble = bundled.map_or(Trouble::BadSoundFont, |_| Trouble::BadBundle);
                (last.into_iter().chain(bundled.cloned()).collect(), trouble)
            }
        };
        if !files.is_empty() {
            self.player.update(cx, |player, cx| {
                player.use_sound_font(files, trouble, cx);
            });
        }
    }

    fn log(&self, event: &HostEvent, cx: &App) {
        let event = match event {
            HostEvent::LibraryNotOpened => self.host.read(cx).library_trouble().map(Event::from),
            HostEvent::Failed { trouble, .. } => Some(Event::Trouble(*trouble)),
            HostEvent::News(news) => Event::of_news(news),
            _ => None,
        };
        if let Some(event) = event {
            (self.system.log)(event);
        }
    }

    fn on_host(&mut self, event: &HostEvent, cx: &mut Context<Self>) {
        self.log(event, cx);
        match event {
            HostEvent::LibraryOpened => self.library_opened(cx),
            HostEvent::GuestWaits { is_next } => self.guest_waits(*is_next, cx),
            HostEvent::Started => {
                self.has_wish = false;
                self.open_stage(cx);
            }
            HostEvent::BroughtBack(_) => self.use_settings(cx),
            HostEvent::Ended => {
                self.busy_at = cx.background_executor().now();
                let was_on_stage = self.screen == Screen::Stage;
                self.begin_break(cx);
                self.leave_stage(cx);
                self.show_score(was_on_stage, cx);
            }
            HostEvent::Failed { trouble, .. } => self.on_failure(*trouble, cx),
            HostEvent::WordsChanged => self.change_stage(cx),
            HostEvent::SingerForgotten(name) => self.forget_name(name, cx),
            // Nothing can be kept, and the line says what may have to do with it.
            HostEvent::LibraryNotOpened => self.library_not_opened(cx),
            HostEvent::SongsChanged
            | HostEvent::News(_)
            | HostEvent::SongSaved(_)
            | HostEvent::WordsNotRead => {}
        }
        let opens = self.host.read(cx).opening_title().is_some();
        self.awaits_stage = self.awaits_stage.filter(|_| opens);
    }

    fn library_not_opened(&mut self, cx: &mut Context<Self>) {
        self.offer_report(cx);
        if let Some(to_try) = &self.to_try {
            (to_try.tell)(words::TRY_IS_OPEN.get(cx));
        }
    }

    /// From now on, everything is as somebody chose it last time.
    fn library_opened(&mut self, cx: &mut Context<Self>) {
        self.offer_report(cx);
        // Also when the same crash was told before: this start is another one.
        let has_plugins = self.plugins.read(cx).has_chosen(cx);
        if has_plugins {
            self.picker.update(cx, Picker::tell_without_plugins);
        }
        self.place_lyrics(cx);
        self.begin_trying(cx);
        self.use_settings(cx);
        let updates = self.host.read(cx).setting(UPDATES) != Some(OFF);
        self.updater
            .update(cx, |updater, cx| updater.set_on(updates, cx));
        self.tell_update(cx);
    }

    /// Shows the package that somebody makes, also when all plugins were off the last time.
    fn begin_trying(&mut self, cx: &mut Context<Self>) {
        let Some(to_try) = self.to_try.take() else {
            return;
        };
        self.host
            .update(cx, |host, cx| host.set_plugins_off(false, cx));
        let (plugins, scripts) = (self.plugins.clone(), self.scripts.clone());
        let trying = cx.new(|cx| Trying::new(to_try, plugins, scripts, cx));
        cx.observe(&trying, |_, _, cx| cx.notify()).detach();
        self.trying = Some(trying);
    }

    /// Shows what the settings say about the look of the app, after a start or when a backup brought something along.
    fn use_settings(&mut self, cx: &mut Context<Self>) {
        let chosen = self.host.read(cx).setting(LANGUAGE);
        if let Some(language) = chosen.and_then(Language::from_code) {
            language.show(cx);
        }
        let chosen = self.host.read(cx).setting(THEME);
        if let Some(theme) = chosen.and_then(Theme::from_code) {
            theme.show(cx);
        }
        self.restore_background(cx);
        self.plugins.update(cx, Plugins::restore);
        if self.host.read(cx).setting(COUNTDOWN) == Some(OFF) {
            self.countdown
                .update(cx, |countdown, cx| countdown.set_on(false, cx));
        }
    }

    /// Whoever has another version than last time hears about it, and nobody at the very first start.
    fn tell_update(&self, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        let last = host.setting(LAST_VERSION);
        if last == Some(VERSION) {
            return;
        }
        // Version 0.1 did not write down which one it was.
        let was_here = last.is_some() || !host.folders().is_empty();
        self.host
            .update(cx, |host, _| host.set_setting(LAST_VERSION, VERSION));
        if was_here {
            self.picker.update(cx, Picker::tell_update);
        }
    }

    /// Tells once that the last run did not end normally, and not again when the same crash comes back.
    fn offer_report(&mut self, cx: &mut Context<Self>) {
        let Some(Unfinished { code }) = self.unfinished.take() else {
            return;
        };
        if let Some(code) = code {
            let told = self.host.read(cx).setting(TOLD).unwrap_or_default();
            let Some(told) = with_code(told, &code) else {
                return;
            };
            self.host
                .update(cx, |host, _| host.set_setting(TOLD, &told));
        }
        self.picker
            .update(cx, |picker, cx| picker.offer_report(true, cx));
    }

    fn on_failure(&mut self, trouble: Trouble, cx: &mut Context<Self>) {
        if self.player.read(cx).song().is_some() {
            return;
        }
        self.scripts
            .update(cx, |scripts, cx| scripts.end_song(None, cx));
        // The next song found no speaker. One that goes while the break still counts may be back in time.
        let is_song = matches!(trouble, Trouble::Song(_));
        let is_over = |it: &Entity<Break>| it.read(cx).seconds_left() == 0;
        if !is_song && self.between_songs.as_ref().is_some_and(is_over) {
            self.end_break(cx);
        }
        self.leave_stage(cx);
    }

    /// Somebody who looks for a song keeps the picker when the next one starts.
    fn open_stage(&mut self, cx: &mut Context<Self>) {
        self.close_taps(cx);
        self.end_break(cx);
        self.score_page = None;
        self.begin_scripts(cx);
        self.set_stage(cx);
        self.song_page = None;
        if self.awaits_stage.take().is_some() {
            // What is typed next is a new search.
            self.search.update(cx, SearchBox::select_all);
            // On another display they are in sight already, and the next key is for the next song.
            if !self.are_lyrics_away() {
                self.show(Screen::Stage, cx);
            }
        }
        // Nothing covers the lyrics of a song that starts.
        if self.screen == Screen::Stage {
            self.summary = None;
        }
    }

    /// The words of the song are other ones, or somebody deleted a name.
    fn change_stage(&mut self, cx: &mut Context<Self>) {
        if self.host.read(cx).singer_on().is_none() {
            self.scripts
                .update(cx, |scripts, _| scripts.forget_singer());
        }
        self.set_stage(cx);
    }

    /// Makes the stage for the song that is on.
    fn set_stage(&mut self, cx: &mut Context<Self>) {
        let Some(song) = self.player.read(cx).song().cloned() else {
            return;
        };
        let player = self.player.clone();
        let singer = self.host.read(cx).singer_on().map(str::to_owned);
        let place = move |cx: &mut App| player.update(cx, |player, _| player.lyric_place());
        let player = self.player.clone();
        let strengths = move |cx: &mut App| player.update(cx, |player, _| player.strengths());
        let player = self.player.clone();
        let beat = move |cx: &mut App| player.update(cx, |player, _| player.beat());
        let scripts = self.scripts.clone();
        self.stage = Some(cx.new(|cx| {
            Stage::new(song.title, song.artist, song.lyrics, place)
                .with_strengths(strengths)
                .with_singer(singer)
                .with_hint(words::SONG_SETTINGS_KEY, words::SONG_SETTINGS)
                .with_scripts(scripts, beat, cx)
        }));
        self.tell_trouble(cx);
        cx.notify();
    }

    /// Says on the stage why the song does not go on.
    fn tell_trouble(&self, cx: &mut Context<Self>) {
        let trouble = self.player.read(cx).trouble().map(words::trouble);
        if let Some(stage) = &self.stage {
            stage.update(cx, |stage, cx| stage.set_trouble(trouble, cx));
        }
    }

    /// Says on the stage where the song goes on.
    fn name_speaker(&self, cx: &mut Context<Self>) {
        let player = self.player.read(cx);
        let speaker = player.speaker().filter(|_| player.song().is_some());
        if let Some(speaker) = speaker.map(|speaker| words::plays_on(&speaker.name)) {
            self.show_value(speaker, cx);
        }
    }

    /// The song is over. A break takes the place of the stage. Without one, the stage waits for the next
    /// song when that is on its way, and has only its title until then.
    fn leave_stage(&mut self, cx: &mut Context<Self>) {
        self.song_page = None;
        let next = self.host.read(cx).opening_title();
        self.stage = next.filter(|_| self.between_songs.is_none()).map(|title| {
            let title = words::opening(&title);
            cx.new(|_| Stage::new(title, None, Vec::new(), |_| Place::default()))
        });
        if self.stage.is_none() && self.between_songs.is_none() {
            self.screen = Screen::Picker;
        }
        cx.notify();
    }

    /// Gives people time to hand over the microphone, when a song waits and nobody chose another one.
    fn begin_break(&mut self, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        if host.is_silent() && host.next_song().is_some() {
            let (host, player) = (self.host.clone(), self.player.clone());
            let (countdown, phones) = (self.countdown.clone(), self.phones.clone());
            let new = cx.new(|cx| Break::new(host, player, countdown, phones, cx));
            cx.observe(&new, |this, _, cx| this.keep_display_on(cx))
                .detach();
            self.set_break(Some(new), cx);
        }
    }

    /// Shows the score of the song that has just ended, when it has one. Somebody who looks for a song keeps the
    /// picker, and a song that is on its way is not kept waiting.
    fn show_score(&mut self, was_on_stage: bool, cx: &mut Context<Self>) {
        let score = self.score.update(cx, |score, _| score.take());
        self.scripts
            .update(cx, |scripts, cx| scripts.end_song(score, cx));
        let Some(score) = score.filter(|_| self.host.read(cx).is_silent()) else {
            return;
        };
        let (host, between_songs) = (self.host.clone(), self.between_songs.as_ref());
        let page = cx.new(|cx| ScorePage::new(score, host, between_songs, cx));
        let clock = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(score_page::LENGTH).await;
            let _ = this.update(cx, Self::end_score);
        });
        self.score_page = Some((page, clock));
        if was_on_stage {
            self.screen = Screen::Stage;
        }
        cx.notify();
    }

    fn end_score(&mut self, cx: &mut Context<Self>) {
        self.score_page = None;
        if self.break_or_stage().is_none() {
            self.screen = Screen::Picker;
        }
        cx.notify();
    }

    fn end_break(&mut self, cx: &mut Context<Self>) {
        if self.between_songs.is_some() {
            self.set_break(None, cx);
        }
    }

    fn set_break(&mut self, between_songs: Option<Entity<Break>>, cx: &mut Context<Self>) {
        self.between_songs = between_songs.clone();
        self.picker
            .update(cx, |picker, cx| picker.set_break(between_songs, cx));
        self.keep_display_on(cx);
        cx.notify();
    }

    fn follow_host(&mut self, cx: &mut Context<Self>) {
        self.tell_queue(cx);
        self.tell_playing(cx);
        let host = self.host.read(cx);
        // Somebody took the last song out of the queue, or none of them opens.
        if self.between_songs.is_some() && host.is_silent() && host.next_song().is_none() {
            self.end_break(cx);
            self.leave_stage(cx);
        }
        self.wait_for_idle(cx);
    }

    /// Somebody is there. The idle screen goes, and does not come for another minute.
    fn touched(&mut self, cx: &mut Context<Self>) {
        self.touched_at = cx.background_executor().now();
        self.busy_at = self.touched_at;
        // The stage would come under the hands of somebody who did not ask for it.
        self.awaits_stage.take_if(|who| *who == Chooser::Guest);
        self.leave_idle(cx);
        self.wait_for_idle(cx);
    }

    /// Whether nobody at the computer is doing something that a stage would interrupt.
    fn is_left_alone(&self, cx: &App) -> bool {
        cx.background_executor().now() - self.touched_at >= HANDS_OFF
            && !self.search.read(cx).is_searching()
            && self.picker.read(cx).name_field().is_none()
    }

    /// Whether everything rests, or would if nothing were on top of it or typed. It may be the middle of the night.
    fn is_asleep(&self, cx: &App) -> bool {
        cx.background_executor().now() - self.busy_at >= REST_AFTER
    }

    /// A song from a phone starts by itself when it is the next one. When everything rests it never makes a sound:
    /// a page can still be open on a phone in the bedroom. And it takes nobody away from the words of a song.
    fn guest_waits(&mut self, is_next: bool, cx: &mut Context<Self>) {
        if self.taps.is_some() {
            self.guest_after_taps |= is_next;
        } else if self.is_asleep(cx) && self.between_songs.is_none() {
            self.has_wish = true;
            // Nobody used these for as long, and they would hide who wants to sing.
            self.close_settings(cx);
            self.summary = None;
            self.leave_idle(cx);
            self.begin_idling(Duration::ZERO, cx);
        } else if is_next {
            self.awaits_stage = self.is_left_alone(cx).then_some(Chooser::Guest);
            self.host.update(cx, Host::sing_next);
        }
    }

    fn leave_idle(&mut self, cx: &mut Context<Self>) {
        self.idling = None;
        self.offered = None;
        if let Some(idle) = self.idle.take() {
            let has_wish = idle.read(cx).wish(cx).is_some();
            // The clock may stay on another display, where Enter is not for this song any more.
            let song = idle.update(cx, Idle::end_offers);
            self.offered = if has_wish {
                Some(Offered::Wish)
            } else {
                song.map(Offered::Song)
            };
            self.keep_display_on(cx);
            cx.notify();
        }
    }

    fn sing_offered(&mut self, cx: &mut Context<Self>) {
        let Some(offered) = self.offered.take() else {
            return;
        };
        self.host.update(cx, |host, cx| match offered {
            Offered::Song(path) => host.sing(&path, cx),
            Offered::Wish => host.sing_next(cx),
        });
        self.awaits_stage = Some(Chooser::Host);
    }

    /// The minute starts when the last song is over, or when somebody was there last.
    fn wait_for_idle(&mut self, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        let has_wish = self.has_wish && host.is_silent() && host.next_song().is_some();
        if !host.is_idle() && !has_wish {
            self.leave_idle(cx);
        } else if self.idling.is_none() {
            self.begin_idling(IDLE_AFTER, cx);
        }
    }

    /// Brings the idle screen after this time, or as soon as nothing is in its way.
    fn begin_idling(&mut self, after: Duration, cx: &mut Context<Self>) {
        self.idling = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(after).await;
            while let Ok(false) = this.update(cx, Self::show_idle) {
                cx.background_executor().timer(IDLE_AFTER).await;
            }
            let rest = cx.background_executor().timer(REST_AFTER - IDLE_AFTER);
            rest.await;
            let _ = this.update(cx, Self::rest);
        }));
    }

    /// Without the song to guess, the clock moves all night.
    fn rest(&mut self, cx: &mut Context<Self>) {
        if self.host.read(cx).lets_guess() {
            on_open(&self.idle, Idle::rest, cx);
            self.keep_display_on(cx);
        }
    }

    /// Gives whether the idle screen is there now. Without songs or without sound, the picker
    /// has to say what to do.
    fn show_idle(&mut self, cx: &mut Context<Self>) -> bool {
        // Somebody may hold a phone to the report.
        let is_free = !self.has_page()
            && (self.has_wish || !self.search.read(cx).is_searching())
            && self.player.read(cx).trouble().is_none()
            && self.host.read(cx).has_songs();
        if is_free {
            let on_display = self.invitation.clone();
            let idle = on_display.unwrap_or_else(|| self.new_idle(cx));
            let host = self.host.clone();
            idle.update(cx, |idle, cx| idle.begin_offers(host, cx));
            self.idle = Some(idle);
            self.keep_display_on(cx);
            cx.notify();
        }
        is_free
    }

    /// Some systems say that the mouse moved when only the picture below it did.
    fn mouse_moved(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        if self.mouse.replace(to) != Some(to) {
            self.touched(cx);
        }
    }

    fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        if screen == Screen::Stage {
            self.summary = None;
        }
        self.song_page = None;
        cx.notify();
    }

    fn leave_picker(&mut self, cx: &mut Context<Self>) {
        let went_back = self.picker.update(cx, Picker::go_back);
        let has_stage = self.player.read(cx).song().is_some() || self.between_songs.is_some();
        if !went_back && has_stage {
            self.show(Screen::Stage, cx);
        }
    }

    fn skip(&mut self, who: Chooser, cx: &mut Context<Self>) {
        // A song would take the place of the music that somebody works on.
        if self.taps.is_some() {
            return;
        }
        self.host.update(cx, Host::skip);
        on_open(&self.between_songs, Break::start_now, cx);
        let may_show = match who {
            // Somebody who types a name keeps the picker.
            Chooser::Host => self.picker.read(cx).name_field().is_none(),
            Chooser::Guest => self.is_left_alone(cx),
        };
        let is_awaited = may_show && self.host.read(cx).opening_title().is_some();
        self.awaits_stage = is_awaited.then_some(who);
    }

    fn remove(&mut self, cx: &mut Context<Self>) {
        match self.keys() {
            // Nobody would see what goes.
            Keys::Settings if !self.countdown.read(cx).holds_song() => {
                on_open(&self.settings, SettingsPage::remove, cx);
            }
            Keys::Picker => {
                self.touched_by_hand(&[Kind::Queue], cx);
                self.picker.update(cx, Picker::remove_from_queue);
            }
            Keys::Taps if !self.countdown.read(cx).holds_song() => {
                on_open(&self.taps, TapPage::remove_words, cx);
            }
            _ => {}
        }
    }

    /// Only the picker says that this version is new.
    fn open_news(&mut self, cx: &mut Context<Self>) {
        if self.keys() == Keys::Picker {
            self.picker.update(cx, Picker::open_news);
        }
    }

    /// All phones are out from now on. Says so where the new code does not show.
    fn change_code(&mut self, cx: &mut Context<Self>) {
        if self.phones.update(cx, Phones::change_code) {
            self.show_value(words::CODE_CHANGED.into(), cx);
            self.picker.update(cx, |picker, cx| {
                picker.say(words::CODE_CHANGED.into(), cx);
            });
        }
    }

    /// Turns all plugins off or on again, and says so on whichever screen is there.
    fn toggle_plugins(&mut self, cx: &mut Context<Self>) {
        let are_off = self.plugins.update(cx, Plugins::toggle_all);
        let said = are_off.map_or_else(Text::into, words::all_plugins);
        self.show_value(said.clone(), cx);
        self.picker
            .update(cx, |picker, cx| picker.say_about_plugins(said.clone(), cx));
        let clock = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE).await;
            let _ = this.update(cx, |this, cx| {
                this.notice = None;
                cx.notify();
            });
        });
        self.notice = Some((said, clock));
        cx.notify();
    }

    /// What the last key did, on the screens that have no place of their own for it. The stage has one, because nothing
    /// covers the lyrics.
    fn notice_here(&self, cx: &App) -> Option<String> {
        let has_place = match self.keys() {
            Keys::Picker | Keys::Stage => true,
            // The page of the plugins says it as long as it is so.
            Keys::Settings => {
                let settings = self.settings.as_ref();
                let has_page = settings.is_some_and(|page| page.read(cx).has_plugins_page());
                has_page && self.host.read(cx).are_plugins_off()
            }
            _ => false,
        };
        let is_free = !has_place || self.countdown.read(cx).holds_song();
        let (said, _) = self.notice.as_ref().filter(|_| is_free)?;
        Some(said.get(cx))
    }

    fn render_notice(&self, window: &Window, cx: &App) -> Option<gpui::Div> {
        let said = self.notice_here(cx)?;
        Some(band("notice", window, cx).child(said))
    }

    /// What is wrong with the package that somebody makes: what, where, and how to put it right.
    fn render_found(&self, window: &Window, cx: &App) -> Option<gpui::Div> {
        let Found { what, place, help } = self.trying.as_ref()?.read(cx).found()?;
        let what = div().text_color(theme::danger(cx)).child(what.get(cx));
        let place = place.as_ref().map(|place| div().child(place.get(cx)));
        let help = help.map(|help| div().text_color(theme::muted(cx)).child(help.get(cx)));
        let band = band("found", window, cx).child(what);
        Some(band.children(place).children(help))
    }

    /// A file that is dropped on the window can only be a plugin. The songs have their folders.
    fn dropped(&mut self, files: &ExternalPaths, cx: &mut Context<Self>) {
        // Nobody would see the question under the countdown.
        let is_seen = !self.countdown.read(cx).holds_song();
        let file = files.paths().first().filter(|_| is_seen).cloned();
        if let Some(file) = file {
            self.offer_plugin(file, cx);
        }
    }

    fn offer_plugin(&mut self, file: PathBuf, cx: &mut Context<Self>) {
        self.close_report(cx);
        if self.settings.is_none() {
            self.toggle_settings(cx);
        }
        on_open(&self.settings, SettingsPage::open_plugins, cx);
        self.plugins
            .update(cx, |plugins, cx| plugins.look_at(file, cx));
    }

    /// Keys that do nothing while they are held down.
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        self.press_free_key(event, cx);
        let Some(key) = OncePressed::new(event, cx) else {
            return;
        };
        cx.stop_propagation();
        match key {
            _ if self.held_key.is_repeat(event) => {}
            OncePressed::Skip => {
                self.touched_by_hand(&[Kind::Playing], cx);
                self.skip(Chooser::Host, cx);
            }
            OncePressed::Remove => self.remove(cx),
            OncePressed::Toggle(page) => self.toggle(page, cx),
            OncePressed::OpenNews => self.open_news(cx),
            OncePressed::ChangeCode => self.change_code(cx),
            OncePressed::TogglePlugins => self.toggle_plugins(cx),
            OncePressed::TryCountdown => self.countdown.update(cx, Countdown::toggle_try),
            OncePressed::MoveLyrics => {
                self.displays.update(cx, |it, cx| it.move_lyrics(1, cx));
            }
        }
    }

    fn toggle(&mut self, page: Page, cx: &mut Context<Self>) {
        match page {
            Page::Settings => self.toggle_settings(cx),
            Page::Report => self.toggle_report(cx),
            Page::Summary => self.toggle_summary(cx),
            Page::Taps => self.toggle_taps(cx),
        }
    }

    fn picker_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        fn acts(
            act: impl Fn(&mut Picker, &mut Context<Picker>) + 'static,
        ) -> impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static {
            move |this, cx| this.picker.update(cx, &act)
        }
        let moves = |by| acts(move |picker, cx| picker.move_selection(by, cx));
        let screen = on::<SelectPrevious>(screen, cx, moves(-1));
        let screen = on::<SelectNext>(screen, cx, moves(1));
        let screen = on::<SelectPageUp>(screen, cx, moves(-PAGE));
        let screen = on::<SelectPageDown>(screen, cx, moves(PAGE));
        let screen = on::<LeavePicker>(screen, cx, Self::leave_picker);
        let screen = on::<SwitchList>(screen, cx, acts(Picker::switch_list));
        let screen = on_first_press(
            screen,
            cx,
            is_enter,
            by_hand(&[Kind::Queue, Kind::Playing], acts(Picker::choose)),
        );
        let screen = on::<SingNow>(
            screen,
            cx,
            by_hand(&[Kind::Queue, Kind::Playing], acts(Picker::sing_selected)),
        );
        let carries = |by| {
            by_hand(
                &[Kind::Queue],
                acts(move |picker, cx| picker.move_in_queue(by, cx)),
            )
        };
        let screen = on::<MoveUp>(screen, cx, carries(-1));
        let screen = on::<MoveDown>(screen, cx, carries(1));
        let screen = on::<NameSinger>(screen, cx, |this, cx| {
            // What is typed next is the name, also when a song that was chosen starts now.
            if this.picker.update(cx, Picker::name_singer) {
                this.awaits_stage = None;
            }
        });
        let takes_turns = by_hand(&[Kind::Queue], acts(Picker::toggle_turns));
        let screen = on_press(screen, cx, is_turns_key, takes_turns);
        let screen = on::<ToggleSkipped>(screen, cx, acts(Picker::toggle_skipped));
        let shows = |list| acts(move |picker, cx| picker.open_list(list, cx));
        let screen = on::<ListAll>(screen, cx, shows(SongList::All));
        let screen = on::<ListFavourites>(screen, cx, shows(SongList::Favourites));
        let screen = on::<ListLately>(screen, cx, shows(SongList::Lately));
        let screen = on::<ListMost>(screen, cx, shows(SongList::Most));
        let screen = on::<ListNever>(screen, cx, shows(SongList::Never));
        let screen = on::<ListLongAgo>(screen, cx, shows(SongList::LongAgo));
        let screen = on_press(screen, cx, is_favourite_key, acts(Picker::toggle_favourite));
        on::<AddFolder>(screen, cx, acts(Picker::ask_for_folder))
    }

    /// The keys while somebody types the name of a singer.
    fn name_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let moves = |by| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                this.picker
                    .update(cx, |picker, cx| picker.move_in_names(by, cx));
            }
        };
        let screen = on::<SelectPrevious>(screen, cx, moves(-1));
        let screen = on::<SelectNext>(screen, cx, moves(1));
        // With turns, a name also changes the order.
        let takes_name = by_hand(&[Kind::Queue], |this, cx| {
            this.picker.update(cx, Picker::use_name);
        });
        let screen = on_first_press(screen, cx, is_enter, takes_name);
        let screen = on::<LeavePicker>(screen, cx, |this, cx| {
            this.picker.update(cx, Picker::end_naming);
        });
        on::<WriteNothing>(screen, cx, |_, _| {})
    }

    /// What is typed goes into this one. On other screens than the picker, that is always the search.
    fn typed_text(&self, cx: &App) -> Entity<SearchBox> {
        let field = match self.keys() {
            Keys::Picker => self.picker.read(cx).name_field(),
            Keys::Taps => self.tap_field(cx),
            Keys::Settings => self.settings_field(cx),
            _ => None,
        };
        field.unwrap_or(&self.search).clone()
    }

    /// The field on the page for the words of a MIDI file.
    fn tap_field<'a>(&self, cx: &'a App) -> Option<&'a Entity<SearchBox>> {
        self.taps.as_ref()?.read(cx).field()
    }

    /// The field in the settings, while somebody writes there.
    fn settings_field<'a>(&self, cx: &'a App) -> Option<&'a Entity<SearchBox>> {
        self.settings.as_ref()?.read(cx).field(cx)
    }

    /// The keys while somebody writes in the settings.
    fn settings_field_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let rows = |by| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                on_open(&this.settings, |page, cx| page.move_selection(by, cx), cx);
            }
        };
        let screen = screen.key_context(NAME);
        let screen = on_seen::<SelectPrevious>(screen, cx, rows(-1));
        let screen = on_seen::<SelectNext>(screen, cx, rows(1));
        let screen = on_press(screen, cx, is_enter, |this, cx| {
            on_open(&this.settings, SettingsPage::choose, cx);
        });
        let screen = on_seen::<LeavePicker>(screen, cx, Self::leave_settings);
        let screen = on::<WriteNothing>(screen, cx, |_, _| {});
        // The page can be in the other window, and then it does not take what is typed by itself.
        let typing = self.settings_field(cx).map(take_typing);
        self.text_keys(screen.children(typing), cx)
    }

    /// Goes back by one step in the settings, or closes them.
    fn leave_settings(&mut self, cx: &mut Context<Self>) {
        let settings = self.settings.clone();
        if !settings.is_some_and(|page| page.update(cx, SettingsPage::go_back)) {
            self.close_settings(cx);
        }
    }

    /// The keys while somebody types into it. The other keys of that page would take letters away from it.
    fn tap_field_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let rows = |by| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                on_open(&this.taps, |page, cx| page.move_line(by, cx), cx);
            }
        };
        let screen = screen.key_context(NAME);
        let screen = on_seen::<SelectPrevious>(screen, cx, rows(-1));
        let screen = on_seen::<SelectNext>(screen, cx, rows(1));
        let screen = on_press(screen, cx, is_enter, Self::go_on_with_taps);
        let screen = on_seen::<LeavePicker>(screen, cx, Self::leave_taps);
        let screen = on::<WriteNothing>(screen, cx, |_, _| {});
        // The page can be in the other window, and then it does not take what is typed by itself.
        let typing = self.tap_field(cx).map(take_typing);
        self.text_keys(screen.children(typing), cx)
    }

    fn text_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        fn edits(
            edit: impl Fn(&mut SearchBox, &mut Context<SearchBox>) + 'static,
        ) -> impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static {
            move |this, cx| this.typed_text(cx).update(cx, &edit)
        }
        let go = |to, selects| edits(move |search, cx| search.go(to, selects, cx));
        let screen = on::<CursorLeft>(screen, cx, go(Move::Left, false));
        let screen = on::<CursorRight>(screen, cx, go(Move::Right, false));
        let screen = on::<CursorStart>(screen, cx, go(Move::Start, false));
        let screen = on::<CursorEnd>(screen, cx, go(Move::End, false));
        let screen = on::<SelectLeft>(screen, cx, go(Move::Left, true));
        let screen = on::<SelectRight>(screen, cx, go(Move::Right, true));
        let screen = on::<SelectStart>(screen, cx, go(Move::Start, true));
        let screen = on::<SelectEnd>(screen, cx, go(Move::End, true));
        let screen = on::<SelectAll>(screen, cx, edits(SearchBox::select_all));
        let screen = on::<DeleteBack>(screen, cx, edits(SearchBox::delete_back));
        let screen = on::<DeleteForward>(screen, cx, edits(SearchBox::delete_forward));
        let screen = on::<Copy>(screen, cx, edits(|search, cx| search.copy(cx)));
        let screen = on::<Cut>(screen, cx, edits(SearchBox::cut));
        on::<Paste>(screen, cx, edits(SearchBox::paste))
    }

    /// Changes the song that is on, and says what it has now.
    fn change_song(
        &mut self,
        change: impl FnOnce(&mut SongSettings),
        say: impl FnOnce(&SongSettings) -> Text<String>,
        cx: &mut Context<Self>,
    ) {
        let changed = self
            .host
            .update(cx, |host, cx| host.change_song(change, cx));
        if let Some(settings) = changed {
            self.show_value(say(&settings), cx);
        }
    }

    fn show_value(&self, value: Text<String>, cx: &mut Context<Self>) {
        if let Some(stage) = &self.stage {
            stage.update(cx, |stage, cx| stage.show_value(value, cx));
        }
    }

    fn change_key(&mut self, by: i8, cx: &mut Context<Self>) {
        let change = |song: &mut SongSettings| {
            let key = Key::new(song.key).semitones();
            song.key = Key::new(key + by).semitones();
        };
        self.change_song(change, |song| words::key(song.key), cx);
    }

    fn change_speed(&mut self, by: i8, cx: &mut Context<Self>) {
        let change = |song: &mut SongSettings| {
            let speed = Speed::new(song.speed).percent();
            song.speed = Speed::new(speed.saturating_add_signed(by)).percent();
        };
        self.change_song(change, |song| words::speed(song.speed), cx);
    }

    fn toggle_guide(&mut self, cx: &mut Context<Self>) {
        let settings = self.host.read(cx).song_settings();
        let song = self.player.read(cx).song();
        let Some((song, settings)) = song.zip(settings) else {
            return;
        };
        if song.guide_channel(&settings).is_none() {
            return self.show_value(words::no_guide(), cx);
        }
        let change = |song: &mut SongSettings| song.has_guide_melody = !song.has_guide_melody;
        self.change_song(change, |song| words::guide(song.has_guide_melody), cx);
    }

    fn toggle_favourite(&mut self, cx: &mut Context<Self>) {
        let is_favourite = self.host.update(cx, Host::toggle_favourite_on);
        if let Some(is_favourite) = is_favourite {
            self.show_value(words::favourite(is_favourite), cx);
        }
    }

    fn go(&mut self, go: impl FnOnce(&mut Player, &mut Context<Player>), cx: &mut Context<Self>) {
        let place = self.player.update(cx, |player, cx| {
            go(player, cx);
            let song = player.song().map(|song| (song.length, song.is_playing));
            song.map(|(length, is_playing)| {
                words::place(player.place().position, length, is_playing)
            })
        });
        if let Some(place) = place {
            self.show_value(place, cx);
        }
    }

    fn open_song_page(&mut self, cx: &mut Context<Self>) {
        if self.host.read(cx).song_settings().is_some() {
            let (host, player) = (self.host.clone(), self.player.clone());
            self.song_page = Some(cx.new(|cx| SongPage::new(host, player, cx)));
            cx.notify();
        }
    }

    fn song_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let moves = |by| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                on_open(&this.song_page, |page, cx| page.move_selection(by, cx), cx);
            }
        };
        let screen = on_seen::<SelectPreviousChoice>(screen, cx, moves(-1));
        let screen = on_seen::<SelectNextChoice>(screen, cx, moves(1));
        let uses = by_hand(&[Kind::Guide], |this, cx| {
            on_open(&this.song_page, SongPage::choose, cx)
        });
        let screen = on_seen::<UseChoice>(screen, cx, uses);
        let screen = on_press(
            screen,
            cx,
            is_tab,
            by_hand(&[Kind::Guide], Self::toggle_guide),
        );
        let screen = on_space(screen, cx, by_hand(&[Kind::Playing], Self::toggle_pause));
        on_seen::<LeaveSongPage>(screen, cx, |this, cx| this.show(Screen::Stage, cx))
    }

    fn toggle_settings(&mut self, cx: &mut Context<Self>) {
        // Nobody would see them.
        if self.countdown.read(cx).holds_song() {
            return;
        }
        self.close_report(cx);
        if self.settings.is_some() {
            return self.close_settings(cx);
        }
        self.pause_taps(cx);
        let parts = Parts {
            host: self.host.clone(),
            player: self.player.clone(),
            microphone: self.microphone.clone(),
            countdown: self.countdown.clone(),
            displays: self.displays.clone(),
            background: self.background.clone(),
            phones: self.phones.clone(),
            score: self.score.clone(),
            plugins: self.plugins.clone(),
            search: self.search.clone(),
        };
        let about = AboutApp {
            updater: self.updater.clone(),
            licenses: self.licenses.clone(),
            logs: self.logs.clone(),
            delete_log: self.system.delete_log.clone(),
        };
        let settings = cx.new(|cx| SettingsPage::new(parts, about, cx));
        cx.subscribe(&settings, |this, _, _: &ReportWanted, cx| {
            this.toggle_report(cx);
        })
        .detach();
        // Other keys work while somebody writes there.
        cx.observe(&settings, |_, _, cx| cx.notify()).detach();
        self.settings = Some(settings);
        cx.notify();
    }

    fn close_settings(&mut self, cx: &mut Context<Self>) {
        if self.settings.take().is_some() {
            self.player.update(cx, Player::end_test);
            self.background.update(cx, Background::forget_refusal);
            self.phones.update(cx, Phones::forget_trouble);
            // Whoever closes the page did not say yes.
            self.plugins.update(cx, |plugins, _| plugins.close());
            cx.notify();
        }
    }

    /// Whether a page is on top of the screen.
    fn has_page(&self) -> bool {
        let is_covered = self.settings.is_some() || self.report.is_some();
        is_covered || self.summary.is_some() || self.taps.is_some()
    }

    fn toggle_report(&mut self, cx: &mut Context<Self>) {
        // Nobody would see it.
        if self.countdown.read(cx).holds_song() {
            return;
        }
        if self.report.is_some() {
            return self.close_report(cx);
        }
        self.pause_taps(cx);
        self.picker
            .update(cx, |picker, cx| picker.offer_report(false, cx));
        let find_report = self.system.find_report.clone();
        let plugins = self.plugins.read(cx).count_for_report(cx);
        self.report = Some(cx.new(|cx| ReportPage::new(find_report, plugins, cx)));
        cx.notify();
    }

    fn close_report(&mut self, cx: &mut Context<Self>) {
        if self.report.take().is_some() {
            cx.notify();
        }
    }

    fn report_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let moves = |by| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                on_open(&this.report, |page, cx| page.move_selection(by, cx), cx);
            }
        };
        let screen = on_seen::<SelectPreviousChoice>(screen, cx, moves(-1));
        let screen = on_seen::<SelectNextChoice>(screen, cx, moves(1));
        // Held down, it would open one email after the other.
        let screen = on_press(screen, cx, is_choice_key, |this, cx| {
            on_open(&this.report, ReportPage::choose, cx);
        });
        on_seen::<LeaveReport>(screen, cx, Self::close_report)
    }

    /// Not on the stage, where it would cover the lyrics.
    fn toggle_summary(&mut self, cx: &mut Context<Self>) {
        let keys = self.keys();
        if keys == Keys::Stage || self.countdown.read(cx).holds_song() {
            return;
        }
        self.close_report(cx);
        self.close_settings(cx);
        self.pause_taps(cx);
        if keys == Keys::Summary {
            self.summary = None;
        } else if self.summary.is_none() {
            let host = self.host.clone();
            self.summary = Some(cx.new(|cx| Summary::new(host, cx)));
        }
        cx.notify();
    }

    fn summary_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let screen = on_press(screen, cx, is_enter, |this, cx| {
            on_open(&this.summary, Summary::save, cx);
        });
        on_seen::<LeaveSummary>(screen, cx, Self::toggle_summary)
    }

    /// From the picker, and never while somebody sings or is about to. Without a library, nothing could be kept.
    fn toggle_taps(&mut self, cx: &mut Context<Self>) {
        let keys = self.keys();
        if self.countdown.read(cx).holds_song() {
            return;
        }
        if keys == Keys::Taps {
            return self.end_taps(cx);
        }
        let host = self.host.read(cx);
        let is_free = host.has_library() && host.is_silent() && self.between_songs.is_none();
        let is_naming = self.picker.read(cx).name_field().is_some();
        if keys == Keys::Picker && is_free && !is_naming {
            let (host, player) = (self.host.clone(), self.player.clone());
            let search = self.search.clone();
            self.taps = Some(cx.new(|cx| TapPage::new(host, player, search, cx)));
            cx.notify();
        }
    }

    /// Somebody closes the page, so the song that waited for that can start.
    fn end_taps(&mut self, cx: &mut Context<Self>) {
        let is_next = self.guest_after_taps;
        self.close_taps(cx);
        if is_next {
            self.guest_waits(is_next, cx);
        }
    }

    fn close_taps(&mut self, cx: &mut Context<Self>) {
        self.guest_after_taps = false;
        if let Some(taps) = self.taps.take() {
            taps.update(cx, TapPage::end);
            cx.notify();
        }
    }

    /// A window that is not in front never hears that a key is up.
    fn pause_taps(&mut self, cx: &mut Context<Self>) {
        on_open(&self.taps, TapPage::pause, cx);
    }

    /// Enter also sings a song that was saved there.
    fn go_on_with_taps(&mut self, cx: &mut Context<Self>) {
        let taps = self.taps.as_ref();
        let saved = taps.and_then(|taps| taps.read(cx).saved_song());
        match saved {
            Some(path) => {
                self.touched_by_hand(&[Kind::Playing], cx);
                self.host.update(cx, |host, cx| host.sing(&path, cx));
                self.awaits_stage = Some(Chooser::Host);
            }
            None => on_open(&self.taps, TapPage::go_on, cx),
        }
    }

    fn leave_taps(&mut self, cx: &mut Context<Self>) {
        let taps = self.taps.clone();
        if taps.is_some_and(|taps| !taps.update(cx, TapPage::go_back)) {
            self.end_taps(cx);
        }
    }

    fn tap_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        fn acts(
            act: impl Fn(&mut TapPage, &mut Context<TapPage>) + 'static,
        ) -> impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static {
            move |this, cx| on_open(&this.taps, &act, cx)
        }
        let lines = |by| acts(move |page, cx| page.move_line(by, cx));
        let moves = |by| acts(move |page, cx| page.move_by(by, cx));
        let screen = on_seen::<SelectPreviousChoice>(screen, cx, lines(-1));
        let screen = on_seen::<SelectNextChoice>(screen, cx, lines(1));
        let screen = on_seen::<Less>(screen, cx, moves(-1));
        let screen = on_seen::<More>(screen, cx, moves(1));
        let screen = on_seen::<ChooseMusic>(screen, cx, acts(TapPage::choose_file));
        let screen = on_seen::<Paste>(screen, cx, acts(TapPage::paste));
        let screen = on_seen::<LeaveTaps>(screen, cx, Self::leave_taps);
        let screen = on_press(screen, cx, is_enter, Self::go_on_with_taps);
        let screen = on_press(screen, cx, is_main("enter"), acts(TapPage::go_further));
        let screen = on_press(screen, cx, is_main("e"), acts(TapPage::change_line));
        let screen = on_press(screen, cx, is_tab, acts(TapPage::toggle_speed));
        // Held down, these would take the work of an hour away in a second, or start the music at each repeat.
        let screen = on_press(
            screen,
            cx,
            is_shifted("left"),
            acts(|page, cx| page.move_piece(-1, cx)),
        );
        let screen = on_press(
            screen,
            cx,
            is_shifted("right"),
            acts(|page, cx| page.move_piece(1, cx)),
        );
        let screen = on_press(screen, cx, is_backspace, acts(TapPage::take_line_back));
        let screen = on_press(screen, cx, is_undo_key, acts(TapPage::undo));
        let screen = on_space(screen, cx, acts(TapPage::press_space));
        screen.on_key_up(cx.listener(|this, event: &KeyUpEvent, _, cx| {
            if event.keystroke.key == "space" {
                on_open(&this.taps, TapPage::let_go, cx);
            }
        }))
    }

    /// Whether what is typed goes into the search. A wrong key must not end the work on a song.
    fn takes_typing(&self, cx: &App) -> bool {
        self.keys() != Keys::Taps && self.settings_field(cx).is_none()
    }

    fn settings_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        fn acts(
            act: impl Fn(&mut SettingsPage, &mut Context<SettingsPage>) + 'static,
        ) -> impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static {
            move |this, cx| on_open(&this.settings, &act, cx)
        }
        let moves = |by| acts(move |page, cx| page.move_selection(by, cx));
        let screen = on_seen::<SelectPreviousChoice>(screen, cx, moves(-1));
        let screen = on_seen::<SelectNextChoice>(screen, cx, moves(1));
        // One press must not answer its own question.
        let screen = on_press(screen, cx, is_enter, acts(SettingsPage::choose));
        let screen = on_press(screen, cx, is_space, acts(SettingsPage::press_space));
        let screen = on_change(screen, cx, "left", -1);
        let screen = on_change(screen, cx, "right", 1);
        on_seen::<LeaveSettings>(screen, cx, Self::leave_settings)
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.player.update(cx, Player::toggle_pause);
    }

    fn break_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let screen = on_seen::<LeaveStage>(screen, cx, |this, cx| this.show(Screen::Picker, cx));
        let starts = by_hand(&[Kind::Playing], |this, cx| {
            on_open(&this.between_songs, Break::start_now, cx);
        });
        let screen = on_seen::<Play>(screen, cx, starts);
        let waits = by_hand(&[Kind::Playing], |this, cx| {
            on_open(&this.between_songs, Break::toggle_wait, cx);
        });
        on_space(screen, cx, waits)
    }

    /// The keys of the score when it stands alone. In a break they are the ones of the break.
    fn score_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let screen = on_press(screen, cx, is_choice_key, Self::end_score);
        on_seen::<LeaveScore>(screen, cx, Self::end_score)
    }

    fn stage_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let play = |this: &mut Self, cx: &mut Context<Self>| this.player.update(cx, Player::play);
        let screen = on_seen::<LeaveStage>(screen, cx, |this, cx| this.show(Screen::Picker, cx));
        let screen = on_space(screen, cx, by_hand(&[Kind::Playing], Self::toggle_pause));
        let screen = on_seen::<Play>(screen, cx, by_hand(&[Kind::Playing], play));
        let key = |by| by_hand(&[Kind::Key], move |this, cx| this.change_key(by, cx));
        let screen = on_seen::<KeyUp>(screen, cx, key(1));
        let screen = on_seen::<KeyDown>(screen, cx, key(-1));
        let back = by_hand(&[Kind::Place], |this, cx| this.go(Player::go_back, cx));
        let screen = on_seen::<Back>(screen, cx, back);
        let forward = by_hand(&[Kind::Place], |this, cx| this.go(Player::go_forward, cx));
        let screen = on_seen::<Forward>(screen, cx, forward);
        let speed = |by| by_hand(&[Kind::Speed], move |this, cx| this.change_speed(by, cx));
        let screen = on_seen::<Slower>(screen, cx, speed(-SPEED_STEP));
        let screen = on_seen::<Faster>(screen, cx, speed(SPEED_STEP));
        let guide = by_hand(&[Kind::Guide], Self::toggle_guide);
        let screen = on_press(screen, cx, is_tab, guide);
        let screen = on_press(screen, cx, is_favourite_key, Self::toggle_favourite);
        on_seen::<OpenSongPage>(screen, cx, Self::open_song_page)
    }
}

/// The list of codes with one more, unless that one is in it. The oldest ones go.
fn with_code(codes: &str, code: &str) -> Option<String> {
    const KEPT: usize = 20;
    let mut codes: Vec<_> = codes.split_whitespace().collect();
    if codes.contains(&code) {
        return None;
    }
    codes.push(code);
    Some(codes[codes.len().saturating_sub(KEPT)..].join(" "))
}

/// Does something on a page, if it is open.
fn on_open<V: 'static>(
    page: &Option<Entity<V>>,
    act: impl FnOnce(&mut V, &mut Context<V>),
    cx: &mut Context<MainWindow>,
) {
    if let Some(page) = page {
        page.update(cx, act);
    }
}

/// Runs `act` when a key for the action `A` is pressed.
fn on<A: gpui::Action>(
    screen: gpui::Div,
    cx: &Context<MainWindow>,
    act: impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static,
) -> gpui::Div {
    screen.on_action(cx.listener(move |this, _: &A, _, cx| act(this, cx)))
}

/// The same for the screens of the song and the settings. While the countdown fills the window nobody sees
/// them, and people who celebrate press many keys.
fn on_seen<A: gpui::Action>(
    screen: gpui::Div,
    cx: &Context<MainWindow>,
    act: impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static,
) -> gpui::Div {
    on::<A>(screen, cx, move |this, cx| {
        if !this.countdown.read(cx).holds_song() {
            act(this, cx);
        }
    })
}

/// The same for Space, which turns something on and off.
fn on_space(
    screen: gpui::Div,
    cx: &Context<MainWindow>,
    act: impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static,
) -> gpui::Div {
    on_press(screen, cx, is_space, act)
}

/// The same for a key that acts once, however long it is held down.
fn on_press(
    screen: gpui::Div,
    cx: &Context<MainWindow>,
    is_key: impl Fn(&Keystroke, &App) -> bool + 'static,
    act: impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static,
) -> gpui::Div {
    on_first_press(screen, cx, is_key, move |this, cx| {
        if !this.countdown.read(cx).holds_song() {
            act(this, cx);
        }
    })
}

/// Runs `act` once for each press of a key, also under the countdown. An action does not know that its key is
/// held down, so this is none. A key that does nothing here must not reach the search either.
fn on_first_press(
    screen: gpui::Div,
    cx: &Context<MainWindow>,
    is_key: impl Fn(&Keystroke, &App) -> bool + 'static,
    act: impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static,
) -> gpui::Div {
    screen.on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
        if !is_key(&event.keystroke, cx) {
            return;
        }
        cx.stop_propagation();
        if !this.held_key.is_repeat(event) {
            act(this, cx);
        }
    }))
}

/// Changes the selected row of the settings with an arrow. The page has to know which presses are repeats, and an
/// action does not.
fn on_change(
    screen: gpui::Div,
    cx: &Context<MainWindow>,
    name: &'static str,
    steps: i8,
) -> gpui::Div {
    screen.on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
        let key = &event.keystroke;
        if key.key != name || key.modifiers.modified() {
            return;
        }
        cx.stop_propagation();
        let is_repeat = this.held_key.is_repeat(event);
        if !this.countdown.read(cx).holds_song() {
            on_open(
                &this.settings,
                |page, cx| page.change(steps, is_repeat, cx),
                cx,
            );
        }
    }))
}

fn is_space(key: &Keystroke, _: &App) -> bool {
    key.key == "space" && !key.modifiers.modified()
}

fn is_enter(key: &Keystroke, _: &App) -> bool {
    key.key == "enter" && !key.modifiers.modified()
}

/// On a page where a row is chosen.
fn is_choice_key(key: &Keystroke, cx: &App) -> bool {
    is_enter(key, cx) || is_space(key, cx)
}

fn is_tab(key: &Keystroke, _: &App) -> bool {
    key.key == "tab" && !key.modifiers.modified()
}

fn is_backspace(key: &Keystroke, _: &App) -> bool {
    key.key == "backspace" && !key.modifiers.modified()
}

/// A key with the main modifier of the system.
fn is_main(name: &'static str) -> impl Fn(&Keystroke, &App) -> bool {
    move |key, cx| key.key == name && key.modifiers == Modifiers::secondary_key(cx)
}

fn is_shifted(name: &'static str) -> impl Fn(&Keystroke, &App) -> bool {
    move |key, _| key.key == name && key.modifiers == Modifiers::shift()
}

fn is_undo_key(key: &Keystroke, cx: &App) -> bool {
    key.key == "z" && key.modifiers == Modifiers::secondary_key(cx)
}

fn is_favourite_key(key: &Keystroke, cx: &App) -> bool {
    key.key == "d" && key.modifiers == Modifiers::secondary_key(cx)
}

fn is_turns_key(key: &Keystroke, cx: &App) -> bool {
    let modifiers = Modifiers {
        shift: true,
        ..Modifiers::secondary_key(cx)
    };
    key.key == "n" && key.modifiers == modifiers
}

/// A place for text on the lower edge of the window, over whatever is there.
fn band(name: &'static str, window: &Window, cx: &App) -> gpui::Div {
    let text_size = theme::text_size(title_bar::room(window));
    div()
        .debug_selector(move || name.to_owned())
        .absolute()
        .bottom_0()
        .w_full()
        .px(text_size)
        .py(text_size / 2.)
        .bg(theme::surface(cx))
        .text_color(theme::text(cx))
        .font(theme::text_font(cx))
        .text_size(text_size)
        .line_height(gpui::relative(theme::LINE_HEIGHT))
}

/// Opens the app's window with `root` in it.
pub fn open<V: Render>(
    cx: &mut App,
    root: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Result<WindowHandle<V>>> {
    theme::load_font(cx);
    // The title bar follows the system otherwise, and is white above a dark screen.
    cx.set_window_appearance(Some(WindowAppearance::Dark));

    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    cx.open_window(options(bounds), root)
}

fn options(bounds: Bounds<Pixels>) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(960.), px(600.))),
        app_id: Some(APP_ID.to_owned()),
        titlebar: Some(TitlebarOptions {
            title: Some(words::APP_NAME.into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Who chose a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Chooser {
    /// Somebody at the computer.
    Host,
    /// Somebody with a phone.
    Guest,
}

/// What Enter sings when it makes the idle screen go.
enum Offered {
    Song(PathBuf),
    /// The song that somebody asked for from a phone.
    Wish,
}

/// The part of the app that the keys are for, in whichever window they are pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keys {
    Picker,
    Stage,
    Song,
    Settings,
    Report,
    Break,
    Score,
    Idle,
    Summary,
    Taps,
}

impl MainWindow {
    fn keys(&self) -> Keys {
        if self.report.is_some() {
            Keys::Report
        } else if self.settings.is_some() {
            Keys::Settings
        } else if self.idle.is_some() {
            Keys::Idle
        } else if self.summary.is_some() {
            Keys::Summary
        } else if self.taps.is_some() {
            Keys::Taps
        } else if self.screen == Screen::Picker {
            Keys::Picker
        } else if self.between_songs.is_some() {
            Keys::Break
        } else {
            self.stage_or_song()
        }
    }

    fn stage_or_song(&self) -> Keys {
        match (&self.stage, &self.song_page) {
            (Some(_), Some(_)) => Keys::Song,
            (Some(_), None) => Keys::Stage,
            (None, _) if self.score_page.is_some() => Keys::Score,
            (None, _) => Keys::Picker,
        }
    }

    /// An empty screen with these keys.
    fn with_keys(&self, keys: Keys, cx: &Context<Self>) -> gpui::Div {
        let screen = div().size_full();
        let screen = match keys {
            Keys::Picker => return self.typing_keys(screen, cx),
            Keys::Stage => self.stage_keys(screen.key_context(STAGE), cx),
            Keys::Song => self.song_keys(screen.key_context(SONG), cx),
            Keys::Summary => self.summary_keys(screen.key_context(SUMMARY), cx),
            Keys::Taps if self.tap_field(cx).is_some() => return self.tap_field_keys(screen, cx),
            Keys::Settings if self.settings_field(cx).is_some() => {
                return self.settings_field_keys(screen, cx);
            }
            Keys::Settings | Keys::Report | Keys::Taps => self.page_keys(keys, screen, cx),
            Keys::Break | Keys::Score | Keys::Idle => self.silent_keys(keys, screen, cx),
        };
        on::<WriteNothing>(screen, cx, |_, _| {})
    }

    /// The keys while no song is on.
    fn silent_keys(&self, keys: Keys, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        match keys {
            Keys::Break => self.break_keys(screen.key_context(BREAK), cx),
            Keys::Score => self.score_keys(screen.key_context(SCORE), cx),
            // Every key has made the idle screen go already.
            _ => {
                let screen = screen.key_context(IDLE);
                let sings = by_hand(&[Kind::Playing], Self::sing_offered);
                on_press(screen, cx, is_enter, sings)
            }
        }
    }

    /// The keys of a page with rows or steps.
    fn page_keys(&self, keys: Keys, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        match keys {
            Keys::Settings => self.settings_keys(screen.key_context(SETTINGS), cx),
            Keys::Report => self.report_keys(screen.key_context(REPORT), cx),
            _ => self.tap_keys(screen.key_context(TAPS), cx),
        }
    }

    /// The keys of the picker, or of the field for a name in it.
    fn typing_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let screen = match self.picker.read(cx).name_field() {
            // Its row can be out of sight, and then it does not take what is typed by itself.
            Some(name) => self
                .name_keys(screen.key_context(NAME), cx)
                .child(take_typing(name)),
            None => self.picker_keys(screen.key_context(PICKER), cx),
        };
        self.text_keys(screen, cx)
    }

    /// What the first window shows, unless that is the picker.
    fn view(&self, keys: Keys) -> Option<AnyView> {
        match keys {
            Keys::Settings => self.settings.clone().map(AnyView::from),
            Keys::Report => self.report.clone().map(AnyView::from),
            Keys::Idle => self.idle.clone().map(AnyView::from),
            Keys::Summary => self.summary.clone().map(AnyView::from),
            Keys::Taps => self.taps.clone().map(AnyView::from),
            Keys::Song => self.song_page.clone().map(AnyView::from),
            Keys::Break | Keys::Score | Keys::Stage => {
                (self.break_or_stage()).filter(|_| !self.are_lyrics_away())
            }
            Keys::Picker => None,
        }
    }

    fn render_screen(&self, cx: &Context<Self>) -> gpui::Div {
        let keys = self.keys();
        let screen = self.with_keys(keys, cx);
        match self.view(keys) {
            Some(view) => {
                let typing = self.takes_typing(cx).then(|| take_typing(&self.search));
                screen.child(view).children(typing)
            }
            // It has the search box in it.
            None => screen.child(self.picker.clone()),
        }
    }

    /// Puts a screen into a window, with what is the same in both windows: the keys that work on every
    /// screen, the countdown, and the sign that the app listens. So no screen can hide that it listens.
    fn with_window_keys(
        &self,
        screen: gpui::Div,
        window: &Window,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let is_listening = self.microphone.read(cx).is_listening();
        let sign = is_listening.then(|| self.render_sign(window, cx));
        let window = div().size_full().relative();
        #[cfg(target_os = "macos")]
        let window = Self::menu_actions(window, cx);
        on::<ToggleFullScreen>(window, cx, |this, cx| {
            this.in_first_window(|window| window.toggle_fullscreen(), cx);
        })
        .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
        // On every screen, because the settings can close before the key is let go.
        .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, _| {
            this.held_key.let_go(&event.keystroke);
        }))
        .on_drop(cx.listener(|this, files: &ExternalPaths, _, cx| {
            this.touched(cx);
            this.dropped(files, cx);
        }))
        .capture_any_mouse_down(cx.listener(|this, _, _, cx| this.touched(cx)))
        .on_scroll(cx.listener(|this, _, _, cx| this.touched(cx)))
        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            this.mouse_moved(event.position, cx);
        }))
        .child(screen.track_focus(&self.focus))
        .child(self.countdown.clone())
        .children(sign)
    }

    /// The sign that the app listens, in the corner that every screen leaves free. It never leaves that corner, so
    /// it moves nothing.
    fn render_sign(&self, window: &Window, cx: &App) -> gpui::Div {
        let room = title_bar::room(window);
        let text_size = theme::text_size(room);
        let place = self.countdown.read(cx).beside(room);
        let free = countdown::corner(room) - place.x;
        let sign = listening(text_size, free, window, cx).absolute();
        let half = text_size * theme::LINE_HEIGHT / 2.;
        let sign = sign.right(place.x).top(place.y - half);
        // A script can draw something bright in this corner, and nothing hides that the app listens.
        sign.when(self.scripts.read(cx).are_seen(), |sign| {
            sign.bg(theme::background(cx))
        })
    }

    /// With the lyrics away, the picker is there while the keys are for the stage. A click in it is for the
    /// picker.
    fn clicked(&mut self, cx: &mut Context<Self>) {
        // A click chooses what Enter would.
        match self.keys() {
            Keys::Picker => self.touched_by_hand(&[Kind::Queue, Kind::Playing], cx),
            Keys::Song => self.touched_by_hand(&[Kind::Guide], cx),
            _ => {}
        }
        let is_picker = self.view(self.keys()).is_none();
        if is_picker && self.screen != Screen::Picker && !self.countdown.read(cx).holds_song() {
            self.show(Screen::Picker, cx);
        }
    }
}

impl Render for MainWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.are_lyrics_away() {
            let room = title_bar::room(window);
            self.scripts.update(cx, |it, _| it.expect_room(room));
        }
        let screen = self.render_screen(cx);
        let screen = screen.capture_any_mouse_down(cx.listener(|this, _, _, cx| this.clicked(cx)));
        let screen = self.with_window_keys(screen, window, cx);
        let screen = screen.children(self.render_found(window, cx));
        let screen = screen.children(self.render_notice(window, cx));
        title_bar::above(screen, window, cx)
    }
}

#[cfg(test)]
mod tests;
