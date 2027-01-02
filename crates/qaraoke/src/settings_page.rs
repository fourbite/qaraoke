//! The settings of the app, from the folders with the songs to its version. The song goes on behind them.

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use gpui::{
    App, AsyncApp, ClipboardItem, ClipboardKind, Context, Entity, EventEmitter, PathPromptOptions,
    Pixels, Render, Rgba, Subscription, Task, Window, div, prelude::*, relative,
};
use qaraoke_engine::SoundDevice;
use qaraoke_library::{Folder, News, ScanProgress};

use crate::{
    background::Background,
    backups::Backups,
    beat::Flash,
    countdown::{self, Countdown},
    displays::Displays,
    host::{Host, HostEvent, SharingNow},
    language::Language,
    microphone::Microphone,
    phones::Phones,
    picker::{
        choose_folders,
        rows::{Look, Selection, hint, hints, narrow, row, wide},
    },
    player::{Player, PlayerEvent, Trouble},
    plugins::Plugins,
    plugins_page::PluginsPage,
    programs::{Programs, ProgramsNow},
    score::{SCORE, Score},
    search_box::SearchBox,
    system::{self, DeleteLog},
    theme::{self, Theme},
    title_bar,
    updates::Updater,
    words::{self, Text},
};

/// The setting that says whether the countdown to the new year is on, and its value when it is not.
pub const COUNTDOWN: &str = "countdown";
pub const OFF: &str = "off";

/// The setting that says whether the idle screen lets people guess a song, with the same values.
pub const GUESS: &str = "guess";

/// The setting that says whether the app updates itself, with the same values.
pub const UPDATES: &str = "updates";

/// The setting with the language that somebody chose. Without one, the language is the one of the system.
pub const LANGUAGE: &str = "language";

/// The setting with the theme that somebody chose.
pub const THEME: &str = "theme";

/// The setting that says which background is on, and its value for the one that moves with the instruments.
pub const BACKGROUND: &str = "background";
pub const MOVING: &str = "moving";

/// How often the page looks which devices are connected.
const LOOK: Duration = Duration::from_secs(2);

/// For one press of a key, in percent.
const VOLUME_STEP: i8 = 5;

/// For one press of a key, in milliseconds. Nobody sees less.
const DELAY_STEP: i16 = 50;

/// How often the level of the microphone moves.
const LEVEL: Duration = Duration::from_millis(100);

/// What the last rows, which are about the app itself, need.
#[derive(Clone)]
pub struct AboutApp {
    pub updater: Entity<Updater>,
    /// The folder with the licenses, when the app has one.
    pub licenses: Option<PathBuf>,
    /// The folder with the log, when there is a place for one.
    pub logs: Option<PathBuf>,
    pub delete_log: DeleteLog,
}

/// The parts of the app that the settings are about.
#[derive(Clone)]
pub struct Parts {
    pub host: Entity<Host>,
    pub player: Entity<Player>,
    pub microphone: Entity<Microphone>,
    pub score: Entity<Score>,
    pub countdown: Entity<Countdown>,
    pub displays: Entity<Displays>,
    pub background: Entity<Background>,
    pub phones: Entity<Phones>,
    pub programs: Entity<Programs>,
    pub plugins: Entity<Plugins>,
    /// For the fields in the settings, which write like it.
    pub search: Entity<SearchBox>,
}

/// Somebody wants to report a problem.
pub struct ReportWanted;

impl EventEmitter<ReportWanted> for SettingsPage {}

pub struct SettingsPage {
    host: Entity<Host>,
    player: Entity<Player>,
    microphone: Entity<Microphone>,
    score: Entity<Score>,
    countdown: Entity<Countdown>,
    displays: Entity<Displays>,
    background: Entity<Background>,
    phones: Entity<Phones>,
    programs: Entity<Programs>,
    plugins: Entity<Plugins>,
    search: Entity<SearchBox>,
    /// In the place of the rows while it is open.
    plugins_page: Option<Entity<PluginsPage>>,
    backups: Entity<Backups>,
    about: AboutApp,
    selected: Selection,
    folders: Vec<Folder>,
    /// What the last scan found, until somebody goes on.
    found: Option<ScanProgress>,
    devices: Vec<SoundDevice>,
    /// The microphones that are connected.
    inputs: Vec<SoundDevice>,
    flash: Flash,
    /// The SoundFont that was chosen last does not work.
    has_failed: bool,
    /// The row that asks a question. The next Enter on it is the answer.
    asks: Option<Choice>,
    /// The code for phones is above the rows.
    has_code: bool,
    /// Programs can come in, so there are rows for their code.
    has_program_code: bool,
    /// How many sentences are under the rows.
    sentences: usize,
    /// The version is on the clipboard.
    has_copied: bool,
    /// Programs have just got a new code.
    is_code_new: bool,
    /// Whether the log is gone, after somebody deleted it.
    is_log_gone: Option<bool>,
    _looks: Task<()>,
    _levels: Task<()>,
    _subscriptions: [Subscription; 13],
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Choice {
    Folder(PathBuf),
    AddFolder,
    LookAgain,
    /// The one with this id. Without an id: the speaker of the system, or no microphone.
    Device(Kind, Option<String>),
    Score,
    Volume,
    LyricDelay,
    SoundFont,
    LyricsDisplay,
    Theme,
    Background,
    Countdown,
    TryCountdown,
    Guess,
    Phones,
    Plugins,
    Programs,
    CopyProgramCode,
    ChangeProgramCode,
    ClearHistory,
    SaveBackup,
    BringBack,
    /// The folder that keeps other computers the same.
    Share,
    DeleteShared,
    /// Tries no more to delete a file that is left in a folder.
    ForgetLeft,
    Language,
    Updates,
    Version,
    System,
    Report,
    OpenLog,
    DeleteLog,
    Licenses,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Speaker,
    Microphone,
}

/// What a row says.
struct Line {
    /// What it is about, on the first row of its kind.
    heading: &'static str,
    text: String,
    /// What it has to do with the choice, or what a key does with it.
    status: String,
}

impl Line {
    fn new(heading: &'static str, text: impl Into<String>, status: impl Into<String>) -> Self {
        Self {
            heading,
            text: text.into(),
            status: status.into(),
        }
    }
}

impl SettingsPage {
    pub fn new(parts: Parts, about: AboutApp, cx: &mut Context<Self>) -> Self {
        let Parts {
            host,
            player,
            microphone,
            score,
            countdown,
            displays,
            background,
            phones,
            programs,
            plugins,
            search,
        } = parts;
        let backups = cx.new(|cx| Backups::new(host.clone(), cx));
        // A question from the last time has no for an answer.
        host.update(cx, |host, _| host.go_on_sharing());
        let subscriptions = [
            cx.observe(&backups, |_, _, cx| cx.notify()),
            cx.observe(&host, |_, _, cx| cx.notify()),
            cx.observe(&player, |_, _, cx| cx.notify()),
            cx.observe(&microphone, |_, _, cx| cx.notify()),
            cx.observe(&countdown, |_, _, cx| cx.notify()),
            cx.observe(&displays, |_, _, cx| cx.notify()),
            cx.observe(&background, |_, _, cx| cx.notify()),
            cx.observe(&phones, |this, _, cx| this.follow_phones(cx)),
            cx.observe(&programs, |this, _, cx| this.follow_programs(cx)),
            cx.observe(&plugins, |_, _, cx| cx.notify()),
            cx.observe(&about.updater, |_, _, cx| cx.notify()),
            cx.subscribe(&player, |this, _, event, cx| {
                if let PlayerEvent::SoundFontRefused = event {
                    this.has_failed = true;
                    cx.notify();
                }
            }),
            cx.subscribe(&host, |this, _, event, cx| this.on_host(event, cx)),
        ];
        let has_code = phones.read(cx).address().is_some();
        let has_program_code = programs.read(cx).address().is_some();
        let speakers = player.read(cx).speakers();
        let microphones = microphone.read(cx).microphones();
        let looks = cx.spawn(async move |this, cx| {
            loop {
                let (speakers, microphones) = (speakers.clone(), microphones.clone());
                let both = async move { (speakers.list(), microphones.list()) };
                let (devices, inputs) = cx.background_spawn(both).await;
                let found = this.update(cx, |this, cx| this.found(devices, inputs, cx));
                if found.is_err() {
                    return;
                }
                cx.background_executor().timer(LOOK).await;
            }
        });
        let levels = cx.spawn(async move |this, cx| {
            let show = |this: &mut Self, cx: &mut Context<Self>| {
                if this.microphone.read(cx).is_listening() {
                    cx.notify();
                }
            };
            while this.update(cx, show).is_ok() {
                cx.background_executor().timer(LEVEL).await;
            }
        });
        Self {
            folders: host.read(cx).folder_states(),
            host,
            player,
            microphone,
            score,
            countdown,
            displays,
            background,
            phones,
            programs,
            plugins,
            search,
            plugins_page: None,
            backups,
            about,
            selected: Selection::default(),
            found: None,
            devices: Vec::new(),
            inputs: Vec::new(),
            flash: Flash::default(),
            has_failed: false,
            asks: None,
            has_code,
            has_program_code,
            sentences: 0,
            has_copied: false,
            is_code_new: false,
            is_log_gone: None,
            _looks: looks,
            _levels: levels,
            _subscriptions: subscriptions,
        }
    }

    fn found(
        &mut self,
        devices: Vec<SoundDevice>,
        inputs: Vec<SoundDevice>,
        cx: &mut Context<Self>,
    ) {
        if self.devices != devices || self.inputs != inputs {
            self.change_rows(|this| (this.devices, this.inputs) = (devices, inputs), cx);
        }
    }

    fn on_host(&mut self, event: &HostEvent, cx: &mut Context<Self>) {
        match event {
            HostEvent::SongsChanged => {
                let folders = self.host.read(cx).folder_states();
                self.change_rows(|this| this.folders = folders, cx);
            }
            HostEvent::News(News::ScanFinished(progress)) => {
                self.found = Some(*progress);
                cx.notify();
            }
            _ => {}
        }
    }

    /// The selection stays on its row when a folder or a device comes or goes.
    fn change_rows(&mut self, change: impl FnOnce(&mut Self), cx: &mut Context<Self>) {
        let selected = self.selected_choice(cx);
        change(self);
        let choices = self.choices(cx);
        let place = choices
            .iter()
            .position(|choice| Some(choice) == selected.as_ref());
        self.selected.follow(place, choices.len());
        cx.notify();
    }

    /// The code takes its place from the rows when it comes, and the one that was used just now has to stay in
    /// sight. After that, someone may be looking around.
    fn follow_phones(&mut self, cx: &mut Context<Self>) {
        let has_code = self.phones.read(cx).address().is_some();
        if std::mem::replace(&mut self.has_code, has_code) != has_code {
            self.selected.show(self.selected.place());
        }
        cx.notify();
    }

    /// The rows for the code of programs come and go with the switch.
    fn follow_programs(&mut self, cx: &mut Context<Self>) {
        let has_code = self.programs.read(cx).address().is_some();
        self.change_rows(|this| this.has_program_code = has_code, cx);
    }

    /// Each sentence takes its place from the rows too, and may be about the one that is selected. When none came or went,
    /// somebody may be looking around.
    fn follow_sentences(&mut self, cx: &App) {
        let sentences = self.sentences(cx).iter().flatten().count();
        if std::mem::replace(&mut self.sentences, sentences) != sentences {
            self.selected.show(self.selected.place());
        }
    }

    fn choices(&self, cx: &App) -> Vec<Choice> {
        let has_library = self.host.read(cx).has_library();
        let folders = self.folders.iter().map(|folder| folder.path.clone());
        let look = (!self.folders.is_empty()).then_some(Choice::LookAgain);
        let folders = folders
            .map(Choice::Folder)
            .chain(has_library.then_some(Choice::AddFolder))
            .chain(look);
        let chosen = self.host.read(cx).chosen_speaker();
        let speakers = ids(&self.devices, chosen)
            .into_iter()
            .map(|id| Choice::Device(Kind::Speaker, id));
        let chosen = self.microphone.read(cx).chosen();
        let microphones = ids(&self.inputs, chosen)
            .into_iter()
            .map(|id| Choice::Device(Kind::Microphone, id));
        let others = [
            Choice::Score,
            Choice::Volume,
            Choice::LyricDelay,
            Choice::SoundFont,
            Choice::LyricsDisplay,
            Choice::Theme,
            Choice::Background,
            Choice::Countdown,
            Choice::TryCountdown,
            Choice::Guess,
            Choice::Phones,
            Choice::Plugins,
            Choice::Programs,
        ];
        let of_programs = [Choice::CopyProgramCode, Choice::ChangeProgramCode];
        let of_programs = of_programs.into_iter().filter(|_| self.has_program_code);
        let files = [
            Choice::ClearHistory,
            Choice::SaveBackup,
            Choice::BringBack,
            Choice::Share,
        ];
        let can_delete = matches!(
            self.host.read(cx).sharing(),
            SharingNow::On(_) | SharingNow::Deleting(_)
        );
        let delete = can_delete.then_some(Choice::DeleteShared);
        let left = self.host.read(cx).has_left().then_some(Choice::ForgetLeft);
        let about = [
            Choice::Language,
            Choice::Updates,
            Choice::Version,
            Choice::System,
            Choice::Report,
        ];
        let log = [Choice::OpenLog, Choice::DeleteLog];
        let log = log.into_iter().filter(|_| self.about.logs.is_some());
        let licenses = self.about.licenses.is_some().then_some(Choice::Licenses);
        let rows = folders.chain(speakers).chain(microphones).chain(others);
        let rows = rows.chain(of_programs).chain(files);
        let rows = rows.chain(delete).chain(left).chain(about);
        let rows = rows.chain(log).chain(licenses);
        rows.collect()
    }

    fn selected_choice(&self, cx: &App) -> Option<Choice> {
        self.choices(cx).into_iter().nth(self.selected.place())
    }

    /// Moves the selection by some places, down when positive, and stops at both ends.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(page) = &self.plugins_page {
            return page.update(cx, |page, cx| page.move_selection(by, cx));
        }
        self.go_on_with(None, cx);
        self.selected.move_by(by, self.choices(cx).len());
        cx.notify();
    }

    /// Goes on with this row. Whatever another one asked has no for an answer.
    fn go_on_with(&mut self, choice: Option<&Choice>, cx: &mut Context<Self>) {
        self.go_on();
        if choice != Some(&Choice::BringBack) {
            self.backups.update(cx, |backups, _| backups.go_on());
        }
        if choice != Some(&Choice::Share) {
            self.host.update(cx, |host, _| host.go_on_sharing());
        }
    }

    /// What the last key did has been seen, and a question has no for an answer.
    fn go_on(&mut self) {
        self.asks = None;
        self.found = None;
        self.has_copied = false;
        self.is_code_new = false;
        self.is_log_gone = None;
    }

    /// Does what the selected row is for.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        if let Some(page) = &self.plugins_page {
            return page.update(cx, PluginsPage::choose);
        }
        let choice = self.selected_choice(cx);
        let was_asked = self.asks.is_some() && self.asks == choice;
        self.has_failed = false;
        self.background.update(cx, Background::forget_refusal);
        self.go_on_with(choice.as_ref(), cx);
        match choice {
            Some(Choice::Folder(folder)) => self.remove_folder(folder, was_asked, cx),
            Some(Choice::AddFolder) => self.ask_for_folder(cx),
            Some(Choice::LookAgain) => self.look_again(cx),
            Some(Choice::Version | Choice::System) => self.copy_version(cx),
            Some(Choice::Report) => cx.emit(ReportWanted),
            Some(Choice::OpenLog) => open_folder(self.about.logs.as_deref(), cx),
            Some(Choice::DeleteLog) => self.delete_log(was_asked, cx),
            Some(Choice::Licenses) => open_folder(self.about.licenses.as_deref(), cx),
            Some(Choice::Device(kind, id)) => self.use_device(kind, id, cx),
            Some(Choice::LyricDelay) => self.player.update(cx, Player::toggle_test),
            Some(Choice::SoundFont) => self.ask_for_sound_font(cx),
            Some(Choice::Background) => self.ask_for_picture(cx),
            Some(Choice::Countdown | Choice::Guess | Choice::Score | Choice::Updates) => {
                self.toggle(choice.as_ref(), cx);
            }
            Some(
                who @ (Choice::Phones
                | Choice::Programs
                | Choice::CopyProgramCode
                | Choice::ChangeProgramCode),
            ) => self.let_in(&who, was_asked, cx),
            Some(Choice::TryCountdown) => self.countdown.update(cx, Countdown::toggle_try),
            Some(Choice::Plugins) => self.open_plugins(cx),
            Some(
                file @ (Choice::SaveBackup
                | Choice::BringBack
                | Choice::Share
                | Choice::DeleteShared
                | Choice::ForgetLeft),
            ) => self.use_files(file, was_asked, cx),
            Some(Choice::ClearHistory) => self.clear_history(was_asked, cx),
            Some(Choice::Volume | Choice::LyricsDisplay | Choice::Theme | Choice::Language)
            | None => {}
        }
        cx.notify();
    }

    /// Space chooses like Enter, but somebody who wants to pause the song must not say yes to a plugin with it.
    pub fn press_space(&mut self, cx: &mut Context<Self>) {
        if self.plugins.read(cx).offer().is_none() {
            self.choose(cx);
        }
    }

    /// Shows the plugins in the place of the rows.
    pub fn open_plugins(&mut self, cx: &mut Context<Self>) {
        if self.plugins_page.is_none() {
            let (plugins, host) = (self.plugins.clone(), self.host.clone());
            let search = self.search.clone();
            let page = cx.new(|cx| PluginsPage::new(plugins, host, search, cx));
            // Other keys work while somebody writes there.
            cx.observe(&page, |_, _, cx| cx.notify()).detach();
            self.plugins_page = Some(page);
            cx.notify();
        }
    }

    pub fn has_plugins_page(&self) -> bool {
        self.plugins_page.is_some()
    }

    /// Goes back from what is open in the settings. Gives `false` when that is nothing.
    pub fn go_back(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(page) = &self.plugins_page else {
            return false;
        };
        if !page.update(cx, PluginsPage::go_back) {
            self.plugins.update(cx, |plugins, _| plugins.close());
            self.plugins_page = None;
            cx.notify();
        }
        true
    }

    /// Where somebody writes something in the settings now.
    pub fn field<'a>(&self, cx: &'a App) -> Option<&'a Entity<SearchBox>> {
        self.plugins_page.as_ref()?.read(cx).field()
    }

    /// The rows for the backup and for the folder of other computers.
    fn use_files(&mut self, choice: Choice, was_asked: bool, cx: &mut Context<Self>) {
        match choice {
            Choice::SaveBackup => self.backups.update(cx, Backups::save),
            Choice::BringBack => self.backups.update(cx, Backups::bring_back),
            Choice::DeleteShared if was_asked => self.host.update(cx, Host::delete_shared),
            Choice::ForgetLeft if was_asked => self.host.update(cx, Host::forget_left),
            Choice::DeleteShared | Choice::ForgetLeft => self.asks = Some(choice),
            _ => self.use_shared(was_asked, cx),
        }
    }

    /// Chooses a folder, says yes to what comes in, or stops.
    fn use_shared(&mut self, was_asked: bool, cx: &mut Context<Self>) {
        match self.host.read(cx).sharing() {
            SharingNow::Off | SharingNow::Deleted => self.ask_for_shared(cx),
            SharingNow::Asking(_) => self.host.update(cx, Host::begin_to_share),
            SharingNow::On(_) if was_asked => self.host.update(cx, Host::stop_sharing),
            SharingNow::On(_) => self.asks = Some(Choice::Share),
            SharingNow::Reading
            | SharingNow::Beginning
            | SharingNow::Stopping
            | SharingNow::Deleting(_) => {}
        }
    }

    fn ask_for_shared(&mut self, cx: &mut Context<Self>) {
        let folders = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(words::SHARE_FOLDER.get(cx).into()),
        });
        let host = self.host.downgrade();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(folders))) = folders.await
                && let Some(folder) = folders.into_iter().next()
            {
                let _ = host.update(cx, |host, cx| host.read_shared(folder, cx));
            }
        })
        .detach();
    }

    fn clear_history(&mut self, was_asked: bool, cx: &mut Context<Self>) {
        if was_asked {
            self.host.update(cx, Host::clear_history);
        } else {
            let has_history = self.host.read(cx).has_history();
            self.asks = has_history.then_some(Choice::ClearHistory);
        }
    }

    /// Makes the value of the selected row bigger, or smaller when negative, by some steps. A key that is held down
    /// repeats, and then a row that is on or off stays as it is: flashing is dangerous for some people.
    pub fn change(&mut self, steps: i8, is_repeat: bool, cx: &mut Context<Self>) {
        if let Some(page) = &self.plugins_page {
            return page.update(cx, |page, cx| page.change(steps, is_repeat, cx));
        }
        let choice = self.selected_choice(cx);
        if choice == Some(Choice::LyricsDisplay) {
            let displays = self.displays.clone();
            return displays.update(cx, |displays, cx| displays.move_lyrics(steps, cx));
        }
        if choice == Some(Choice::Background) {
            return self.toggle_moving(is_repeat, cx);
        }
        self.host.update(cx, |host, cx| match choice {
            Some(Choice::Language) => {
                let language = Language::toward(steps);
                host.set_setting(LANGUAGE, language.code());
                language.show(cx);
            }
            Some(Choice::Theme) => {
                let theme = Theme::current(cx).step(steps);
                host.set_setting(THEME, theme.code());
                theme.show(cx);
            }
            Some(Choice::Volume) => host.change_volume(steps * VOLUME_STEP, cx),
            Some(Choice::LyricDelay) => {
                host.change_lyric_delay(i16::from(steps) * DELAY_STEP, cx);
            }
            _ => {}
        });
    }

    fn toggle_moving(&self, is_repeat: bool, cx: &mut Context<Self>) {
        if !is_repeat {
            let moves = !Background::moves(cx);
            self.background
                .update(cx, |background, cx| background.set_moving(moves, cx));
        }
    }

    /// Takes away what the selected row has, when that is a picture.
    pub fn remove(&mut self, cx: &mut Context<Self>) {
        if self.can_remove(cx) {
            self.background.update(cx, Background::remove);
        }
    }

    fn can_remove(&self, cx: &App) -> bool {
        self.plugins_page.is_none()
            && self.selected_choice(cx) == Some(Choice::Background)
            && Background::has_picture(cx)
    }

    fn use_device(&self, kind: Kind, id: Option<String>, cx: &mut Context<Self>) {
        match kind {
            Kind::Speaker => self
                .host
                .update(cx, |host, cx| host.choose_speaker(id.as_deref(), cx)),
            Kind::Microphone => self
                .microphone
                .update(cx, |microphone, cx| microphone.choose(id, cx)),
        }
    }

    fn remove_folder(&mut self, folder: PathBuf, was_asked: bool, cx: &mut Context<Self>) {
        if !was_asked {
            self.asks = Some(Choice::Folder(folder));
            return;
        }
        self.host
            .update(cx, |host, cx| host.remove_folder(&folder, cx));
        // The library needs a moment for a large one.
        self.change_rows(|this| this.folders.retain(|one| one.path != folder), cx);
    }

    fn ask_for_folder(&mut self, cx: &mut Context<Self>) {
        let folders = choose_folders(cx);
        let host = self.host.downgrade();
        cx.spawn(async move |_, cx| {
            if let Some(folders) = folders.await {
                let _ = host.update(cx, |host, _| {
                    folders.iter().for_each(|folder| host.add_folder(folder));
                });
            }
        })
        .detach();
    }

    fn look_again(&self, cx: &App) {
        let host = self.host.read(cx);
        // The one that goes on finds the same.
        if host.scan_progress().is_none() {
            host.scan();
        }
    }

    /// In one line, because a field of a form takes no more.
    fn copy_version(&mut self, cx: &mut Context<Self>) {
        let about = format!(
            "{} {}, {}",
            words::APP_NAME,
            system::VERSION,
            system::name()
        );
        self.copy(about, cx);
    }

    fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_clipboard(ClipboardKind::Standard, ClipboardItem::new_string(text));
        self.has_copied = true;
    }

    fn delete_log(&mut self, was_asked: bool, cx: &mut Context<Self>) {
        if !was_asked {
            self.asks = Some(Choice::DeleteLog);
            return;
        }
        let answer = (self.about.delete_log)();
        cx.spawn(async move |this, cx| {
            let is_gone = answer.recv().await.unwrap_or(false);
            let _ = this.update(cx, |this, cx| {
                this.is_log_gone = Some(is_gone);
                cx.notify();
            });
        })
        .detach();
    }

    /// Turns the countdown on or off, the song to guess, the score, or the updates.
    fn toggle(&mut self, choice: Option<&Choice>, cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        match choice {
            Some(Choice::Guess) => self.keep_switch(GUESS, !host.lets_guess(), cx),
            // What the row says is no switch without one.
            Some(Choice::Score) if self.microphone.read(cx).chosen().is_none() => {}
            Some(Choice::Score) => self.keep_switch(SCORE, !host.wants_score(), cx),
            Some(Choice::Updates) => self.toggle_updates(cx),
            _ => self.toggle_countdown(cx),
        }
    }

    fn toggle_countdown(&mut self, cx: &mut Context<Self>) {
        let is_on = !self.countdown.read(cx).is_on();
        self.countdown
            .update(cx, |countdown, cx| countdown.set_on(is_on, cx));
        self.keep_switch(COUNTDOWN, is_on, cx);
    }

    fn keep_switch(&self, name: &str, is_on: bool, cx: &mut Context<Self>) {
        let value = if is_on { "on" } else { OFF };
        self.host
            .update(cx, |host, _| host.set_setting(name, value));
    }

    fn toggle_updates(&mut self, cx: &mut Context<Self>) {
        // What the row says is no switch then.
        let Ok(was_on) = self.about.updater.read(cx).is_on() else {
            return;
        };
        let is_on = !was_on;
        self.about
            .updater
            .update(cx, |updater, cx| updater.set_on(is_on, cx));
        self.keep_switch(UPDATES, is_on, cx);
    }

    /// The first time, it says who can use it before anybody can.
    fn toggle_phones(&mut self, was_asked: bool, cx: &mut Context<Self>) {
        let phones = self.phones.clone();
        let asks = !phones.read(cx).is_on() && !phones.read(cx).is_told(cx);
        if asks && !was_asked {
            self.asks = Some(Choice::Phones);
            return;
        }
        phones.update(cx, |phones, cx| {
            phones.keep_told(cx);
            phones.toggle(cx);
        });
    }

    /// Whoever may come in from outside of the app.
    fn let_in(&mut self, who: &Choice, was_asked: bool, cx: &mut Context<Self>) {
        match who {
            Choice::Phones => self.toggle_phones(was_asked, cx),
            Choice::Programs => self.toggle_programs(was_asked, cx),
            Choice::ChangeProgramCode => self.change_program_code(was_asked, cx),
            _ => {
                if let Some(code) = self.programs.read(cx).code(cx) {
                    self.copy(code.to_string(), cx);
                }
            }
        }
    }

    /// The first time, it says what they can do before anybody can.
    fn toggle_programs(&mut self, was_asked: bool, cx: &mut Context<Self>) {
        if was_asked || self.programs.read(cx).is_told(cx) {
            self.programs.update(cx, Programs::toggle);
        } else {
            self.asks = Some(Choice::Programs);
        }
    }

    /// Somebody has to write the new one into every program.
    fn change_program_code(&mut self, was_asked: bool, cx: &mut Context<Self>) {
        if was_asked {
            self.programs.update(cx, Programs::change_code);
            self.is_code_new = true;
        } else {
            self.asks = Some(Choice::ChangeProgramCode);
        }
    }

    fn ask_for_sound_font(&mut self, cx: &mut Context<Self>) {
        let player = self.player.downgrade();
        ask_for_file(cx, move |file, cx| {
            let _ = player.update(cx, |player, cx| {
                player.use_sound_font(vec![file], Trouble::BadSoundFont, cx);
            });
        });
    }

    fn ask_for_picture(&mut self, cx: &mut Context<Self>) {
        let background = self.background.downgrade();
        ask_for_file(cx, move |file, cx| {
            let _ = background.update(cx, |background, cx| background.choose(file, cx));
        });
    }

    fn describe(&self, choice: &Choice, cx: &App) -> Line {
        let player = self.player.read(cx);
        let line = |heading: Text, text, status| Line::new(heading.get(cx), text, status);
        match choice {
            Choice::Folder(_) | Choice::AddFolder | Choice::LookAgain => {
                self.describe_folders(choice, cx)
            }
            Choice::Version | Choice::System | Choice::Report | Choice::Licenses => {
                self.describe_about(choice, cx)
            }
            Choice::OpenLog => line(
                words::LOG,
                words::OPEN_LOG.get(cx).to_owned(),
                words::OPEN.get(cx),
            ),
            Choice::DeleteLog => self.describe_delete_log(cx),
            Choice::Device(kind, id) => self.describe_device(*kind, id.as_deref(), cx),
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
            Choice::Theme => {
                let theme = words::theme(Theme::current(cx)).get(cx).to_owned();
                line(words::THEME, theme, words::ARROW_KEYS)
            }
            Choice::Background => line(
                words::BACKGROUND,
                self.background_text(cx).get(cx).to_owned(),
                words::CHANGE_OR_CHOOSE_FILE.get(cx),
            ),
            Choice::SaveBackup
            | Choice::BringBack
            | Choice::Share
            | Choice::DeleteShared
            | Choice::ForgetLeft => self.describe_files(choice, cx),
            Choice::Countdown | Choice::Guess | Choice::Score => self.describe_switch(choice, cx),
            Choice::Phones
            | Choice::Programs
            | Choice::CopyProgramCode
            | Choice::ChangeProgramCode => self.describe_way_in(choice, cx),
            Choice::Plugins => {
                let plugins = self.plugins.read(cx);
                let text = words::plugins(plugins.count(cx), plugins.added().len());
                line(words::PLUGINS, text.get(cx), words::OPEN.get(cx))
            }
            Choice::Updates => {
                let text = words::updates(self.about.updater.read(cx).is_on());
                line(words::UPDATES, text.get(cx).to_owned(), "")
            }
            Choice::TryCountdown => Line::new("", words::TRY.get(cx), words::TRY_KEY),
            Choice::ClearHistory => self.describe_history(cx),
            Choice::Language => {
                let language = words::language(Language::current(cx));
                Line::new(words::LANGUAGE, language, words::ARROW_KEYS)
            }
        }
    }

    fn describe_files(&self, choice: &Choice, cx: &App) -> Line {
        let backups = self.backups.read(cx);
        let (heading, (text, status)) = match choice {
            Choice::Share => return self.describe_shared(cx),
            Choice::DeleteShared => return self.describe_delete_shared(cx),
            Choice::ForgetLeft if self.asks.as_ref() == Some(choice) => {
                ("", (words::FORGET_LEFT_QUESTION.into(), words::STOP))
            }
            Choice::ForgetLeft => ("", (words::FORGET_LEFT.into(), words::NO_STATUS)),
            Choice::SaveBackup => (words::BACKUP.get(cx), backups.save_text()),
            _ => ("", backups.bring_back_text()),
        };
        Line::new(heading, text.get(cx), status.get(cx))
    }

    fn describe_shared(&self, cx: &App) -> Line {
        let is_asked = self.asks == Some(Choice::Share);
        let (text, status) = match self.host.read(cx).sharing() {
            SharingNow::Off => (words::SHARE_FOLDER.into(), words::NO_STATUS),
            SharingNow::Deleted => (words::SHARE_FOLDER.into(), words::DELETED),
            SharingNow::Reading => (words::OPENING.into(), words::NO_STATUS),
            SharingNow::Asking(contents) => (words::comes_in(&contents), words::BEGIN),
            SharingNow::Beginning => (words::BEGINNING.into(), words::NO_STATUS),
            SharingNow::On(_) if is_asked => (words::STOP_SHARING_QUESTION.into(), words::STOP),
            SharingNow::On(folder) | SharingNow::Deleting(folder) => {
                let folder = folder.display().to_string();
                return Line::new(words::SHARING.get(cx), folder, words::IN_USE.get(cx));
            }
            SharingNow::Stopping => (words::STOPPING.into(), words::NO_STATUS),
        };
        Line::new(words::SHARING.get(cx), text.get(cx), status.get(cx))
    }

    fn describe_delete_shared(&self, cx: &App) -> Line {
        let is_deleting = matches!(self.host.read(cx).sharing(), SharingNow::Deleting(_));
        let (text, status) = if is_deleting {
            (words::DELETING, words::NO_STATUS)
        } else if self.asks == Some(Choice::DeleteShared) {
            (words::DELETE_SHARED_QUESTION, words::DELETE)
        } else {
            (words::DELETE_SHARED, words::NO_STATUS)
        };
        Line::new("", text.get(cx), status.get(cx))
    }

    /// What somebody has to know before the next Enter, also when something else does not work.
    fn about_shared(&self, choice: &Choice, cx: &App) -> Option<Text> {
        let sharing = self.host.read(cx).sharing();
        match (choice, sharing) {
            (Choice::Share, SharingNow::Asking(_)) => Some(words::NAMES_GO_ALONG),
            (Choice::Share, SharingNow::On(_)) if self.asks.as_ref() != Some(choice) => {
                Some(words::NAMES_GO_ALONG)
            }
            (Choice::Share | Choice::DeleteShared, SharingNow::On(_) | SharingNow::Deleted) => {
                Some(words::DELETED_FILES_STAY)
            }
            _ => None,
        }
    }

    fn describe_history(&self, cx: &App) -> Line {
        let (text, status) = if !self.host.read(cx).has_history() {
            (words::NO_HISTORY, "")
        } else if self.asks == Some(Choice::ClearHistory) {
            (words::CLEAR_HISTORY_QUESTION, words::CLEAR.get(cx))
        } else {
            (words::CLEAR_HISTORY, "")
        };
        Line::new(words::HISTORY.get(cx), text.get(cx), status)
    }

    fn describe_switch(&self, choice: &Choice, cx: &App) -> Line {
        let (heading, is_on) = match choice {
            Choice::Score if self.microphone.read(cx).chosen().is_none() => {
                let text = words::SCORE_NEEDS_MICROPHONE.get(cx);
                return Line::new(words::SCORE.get(cx), text, "");
            }
            Choice::Score => (words::SCORE, self.score.read(cx).is_on(cx)),
            Choice::Guess => (words::GUESS, self.host.read(cx).lets_guess()),
            _ => (words::COUNTDOWN, self.countdown.read(cx).is_on()),
        };
        Line::new(heading.get(cx), words::on_or_off(is_on).get(cx), "")
    }

    fn describe_phones(&self, cx: &App) -> Line {
        let phones = self.phones.read(cx);
        let heading = words::PHONES.get(cx);
        if self.asks == Some(Choice::Phones) {
            let question = words::PHONES_QUESTION.get(cx);
            Line::new(heading, question, words::TURN_ON.get(cx))
        } else if phones.is_on() {
            Line::new(heading, words::phones(phones.count()).get(cx), "")
        } else {
            Line::new(heading, words::on_or_off(false).get(cx), "")
        }
    }

    fn describe_way_in(&self, choice: &Choice, cx: &App) -> Line {
        match choice {
            Choice::Phones => self.describe_phones(cx),
            Choice::Programs => self.describe_programs(cx),
            Choice::ChangeProgramCode => self.describe_new_code(cx),
            _ => {
                let address = self.programs.read(cx).address();
                let copy = self.copy_text(choice, cx, words::COPY_CODE);
                Line::new("", address.unwrap_or_default(), copy.get(cx))
            }
        }
    }

    fn describe_programs(&self, cx: &App) -> Line {
        let heading = words::PROGRAMS.get(cx);
        if self.asks == Some(Choice::Programs) {
            let question = words::PROGRAMS_QUESTION.get(cx);
            return Line::new(heading, question, words::TURN_ON.get(cx));
        }
        let now = self.programs.read(cx).now(cx);
        // That key brings them back with the plugins.
        let key = if now == ProgramsNow::OffWithPlugins {
            words::PLUGINS_KEY
        } else {
            ""
        };
        Line::new(heading, words::programs(now).get(cx), key)
    }

    fn describe_new_code(&self, cx: &App) -> Line {
        let (text, status) = if self.asks == Some(Choice::ChangeProgramCode) {
            (words::NEW_CODE_QUESTION, words::USE_NEW_CODE)
        } else if self.is_code_new {
            (words::CODE_IS_NEW, words::NO_STATUS)
        } else {
            (words::CHANGE_PROGRAM_CODE, words::NO_STATUS)
        };
        Line::new("", text.get(cx), status.get(cx))
    }

    /// What Enter does on a row that copies something, or that it was just done.
    fn copy_text(&self, choice: &Choice, cx: &App, copies: Text) -> Text {
        if self.has_copied && self.selected_choice(cx).as_ref() == Some(choice) {
            words::COPIED
        } else {
            copies
        }
    }

    fn background_text(&self, cx: &App) -> Text {
        if self.background.read(cx).is_busy() {
            words::OPENING
        } else if Background::moves(cx) {
            words::MOVING_PICTURE
        } else if Background::has_picture(cx) {
            words::YOUR_PICTURE
        } else {
            words::NO_FILE
        }
    }

    fn describe_folders(&self, choice: &Choice, cx: &App) -> Line {
        let is_first = self.choices(cx).first() == Some(choice);
        let heading = if is_first { words::FOLDERS.get(cx) } else { "" };
        let Choice::Folder(path) = choice else {
            let text = match choice {
                Choice::AddFolder => words::ADD_FOLDER.into(),
                _ => self.look_text(cx),
            };
            return Line::new(heading, text.get(cx), "");
        };
        if self.asks.as_ref() == Some(choice) {
            let name = path.file_name().unwrap_or(path.as_os_str());
            let question = words::remove_folder_question(&name.to_string_lossy());
            return Line::new(heading, question.get(cx), words::REMOVE_FOLDER.get(cx));
        }
        let songs = self
            .folder(path)
            .map(|folder| words::songs_in(folder.songs, folder.is_available));
        let songs = songs.map(|songs| songs.get(cx)).unwrap_or_default();
        Line::new(heading, path.display().to_string(), songs)
    }

    fn folder(&self, path: &Path) -> Option<&Folder> {
        self.folders.iter().find(|folder| folder.path == path)
    }

    /// What the row that looks again says: how far it is, what it found, or what it does.
    fn look_text(&self, cx: &App) -> Text<String> {
        let progress = self.host.read(cx).scan_progress();
        let going_on = progress.map(words::scanning);
        going_on
            .or_else(|| self.found.map(words::found))
            .unwrap_or_else(|| words::LOOK_AGAIN.into())
    }

    fn describe_about(&self, choice: &Choice, cx: &App) -> Line {
        let copy = self.copy_text(choice, cx, words::COPY).get(cx);
        match choice {
            Choice::Version => {
                let version = words::version(system::VERSION).get(cx);
                Line::new(words::ABOUT.get(cx), version, copy)
            }
            Choice::System => Line::new("", system::name(), copy),
            Choice::Report => Line::new("", words::REPORT.get(cx), words::REPORT_KEY),
            _ => Line::new("", words::LICENSES.get(cx), words::OPEN.get(cx)),
        }
    }

    fn describe_delete_log(&self, cx: &App) -> Line {
        if self.asks == Some(Choice::DeleteLog) {
            let question = words::DELETE_LOG_QUESTION.get(cx);
            return Line::new("", question, words::DELETE.get(cx));
        }
        let status = match self.is_log_gone {
            Some(true) => words::DELETED,
            Some(false) => words::NOT_DELETED,
            None => words::NO_STATUS,
        };
        Line::new("", words::DELETE_LOG.get(cx), status.get(cx))
    }

    fn describe_device(&self, kind: Kind, id: Option<&str>, cx: &App) -> Line {
        let (heading, chosen, text) = match kind {
            Kind::Speaker => {
                let chosen = self.host.read(cx).chosen_speaker();
                (words::SPEAKER, chosen, self.speaker_text(id, cx))
            }
            Kind::Microphone => {
                let chosen = self.microphone.read(cx).chosen();
                (words::MICROPHONE, chosen, self.microphone_text(id, cx))
            }
        };
        // The first row is the one without a device.
        let heading = if id.is_none() { heading.get(cx) } else { "" };
        let status = if chosen == id {
            words::IN_USE.get(cx)
        } else {
            ""
        };
        Line::new(heading, text, status)
    }

    fn microphone_text(&self, id: Option<&str>, cx: &App) -> String {
        let name = id.map(|id| name_of(&self.inputs, id).unwrap_or(words::MICROPHONE_AWAY.get(cx)));
        name.unwrap_or(words::NO_MICROPHONE.get(cx)).to_owned()
    }

    fn speaker_text(&self, id: Option<&str>, cx: &App) -> String {
        let Some(id) = id else {
            let chosen = self.host.read(cx).chosen_speaker();
            let playing = self.player.read(cx).speaker();
            // Another one plays while the chosen one is there.
            let playing = playing.filter(|playing| chosen != Some(&playing.id));
            return words::system_speaker(playing.map(|playing| playing.name.as_str())).get(cx);
        };
        let name = name_of(&self.devices, id);
        name.unwrap_or(words::SPEAKER_AWAY.get(cx)).to_owned()
    }
}

/// The ids for the rows of the speakers or the microphones: the one that is no device, the ones that are
/// connected, and the chosen one also while it is away.
fn ids(devices: &[SoundDevice], chosen: Option<&str>) -> Vec<Option<String>> {
    let away = chosen.filter(|id| name_of(devices, id).is_none());
    let connected = devices.iter().map(|device| device.id.as_str());
    let all = connected.chain(away).map(str::to_owned).map(Some);
    std::iter::once(None).chain(all).collect()
}

fn name_of<'a>(devices: &'a [SoundDevice], id: &str) -> Option<&'a str> {
    let device = devices.iter().find(|device| device.id == id);
    device.map(|device| device.name.as_str())
}

/// Does something with the file that somebody chooses, also when the page is closed by then.
pub(crate) fn ask_for_file<V: 'static>(
    cx: &mut Context<V>,
    then: impl FnOnce(PathBuf, &mut AsyncApp) + 'static,
) {
    let files = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some(words::CHOOSE_FILE.get(cx).into()),
    });
    cx.spawn(async move |_, cx| {
        if let Ok(Ok(Some(files))) = files.await
            && let Some(file) = files.into_iter().next()
        {
            then(file, cx);
        }
    })
    .detach();
}

impl Render for SettingsPage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match &self.plugins_page {
            Some(page) => page.clone().into_any_element(),
            None => self.render_rows(window, cx).into_any_element(),
        }
    }
}

impl SettingsPage {
    fn render_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::Div {
        let text_size = theme::text_size(title_bar::room(window));
        let corner = countdown::corner(title_bar::room(window));
        let beat = self.player.update(cx, |player, _| player.beat_place());
        if beat.is_some() {
            window.request_animation_frame();
        }
        let light = beat.map(|beat| self.flash.is_on(beat));
        self.follow_sentences(cx);
        let length = self.choices(cx).len();
        let row =
            move |this: &Self, place, cx: &Context<Self>| this.choice_row(place, text_size, cx);
        let list = self.selected.render("setting", length, cx, row);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(render_head(light, text_size, cx).pr(corner))
            .children(self.render_phones(text_size, window, cx))
            .child(div().flex_1().min_h_0().py(text_size / 2.).child(list))
            .child(self.render_foot(text_size, cx))
    }
}

/// A bar that is as long as the sound is loud.
fn render_level(level: f32, color: Rgba) -> gpui::Div {
    let bar = div().h_full().w(relative(level)).bg(color);
    div()
        .flex_none()
        .w(relative(0.3))
        .h(relative(0.25))
        .child(bar.debug_selector(|| "level".to_owned()))
}

fn open_folder(folder: Option<&Path>, cx: &App) {
    if let Some(folder) = folder {
        cx.open_with_system(folder);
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
        .bg(theme::surface(cx))
        .child(title.get(cx));
    // Small, so that it is no danger to anyone.
    head.children(light.map(|is_on| {
        let color = if is_on {
            theme::accent(cx)
        } else {
            theme::background(cx)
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
            if place != this.selected.place() {
                this.go_on_with(None, cx);
            }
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
        let muted = look.color(theme::muted(cx), cx);
        row.child(narrow(heading.to_owned(), 0.25, muted))
            .child(self.render_text(&choice, text, look, cx))
            .child(narrow(status, 0.25, muted))
    }

    fn render_text(&self, choice: &Choice, text: String, look: Look, cx: &App) -> gpui::Div {
        match choice {
            Choice::Folder(path) if self.asks.as_ref() != Some(choice) => {
                let color = if self.folder(path).is_some_and(|folder| folder.is_available) {
                    theme::text(cx)
                } else {
                    theme::muted(cx)
                };
                // The end of a path says which folder it is.
                wide(text, look.color(color, cx)).text_ellipsis_start()
            }
            // It is the folder most of the time.
            Choice::Share => wide(text, look.color(theme::text(cx), cx)).text_ellipsis_start(),
            Choice::Device(Kind::Microphone, Some(id))
                if self.microphone.read(cx).chosen() == Some(id) =>
            {
                let level = self.microphone.read(cx).level();
                let color = look.color(theme::accent(cx), cx);
                let level = level.map(|level| render_level(level, color));
                wide(text, look.color(theme::text(cx), cx))
                    .flex()
                    .items_center()
                    .justify_between()
                    .children(level)
            }
            _ => wide(text, look.color(theme::text(cx), cx)),
        }
    }

    /// The sentence for the user when something does not work.
    fn trouble(&self, cx: &App) -> Option<String> {
        let trouble = self.player.read(cx).trouble().map(words::trouble);
        let trouble = trouble.map(|trouble| trouble.get(cx));
        let refused = self
            .has_failed
            .then(|| words::SOUND_FONT_REFUSED.get(cx).to_owned());
        let refusal = self.background.read(cx).refusal();
        let refusal = refusal.map(|refusal| words::refused_picture(refusal).get(cx).to_owned());
        let no_phones = self.phones.read(cx).trouble();
        let no_phones = no_phones.map(|why| words::no_phones(why).get(cx).to_owned());
        let deaf = self.microphone.read(cx).deaf().map(words::deaf);
        let deaf = deaf.map(|deaf| deaf.get(cx).to_owned());
        let backup = self.backups.read(cx).trouble();
        let backup = backup.map(|backup| backup.get(cx));
        let not_shared = self.host.read(cx).not_shared().map(words::not_shared);
        let not_shared = not_shared.map(|why| why.get(cx).to_owned());
        let no_programs = self.programs.read(cx).now(cx) == ProgramsNow::Refused;
        let no_programs = no_programs.then(|| words::NO_PROGRAMS.get(cx).to_owned());
        let of_devices = no_phones.or(no_programs).or(deaf);
        let of_files = backup.or(not_shared);
        trouble.or(refused).or(refusal).or(of_devices).or(of_files)
    }

    /// How phones join, while they can: the code, the same as text, and what to check when one does not get here.
    fn render_phones(&self, text_size: Pixels, window: &Window, cx: &App) -> Option<gpui::Div> {
        let phones = self.phones.read(cx);
        let address = phones.address()?;
        let (before, code) = address.trim_end_matches('/').rsplit_once('/')?;
        let muted = |text: Text| div().text_color(theme::muted(cx)).child(text.get(cx));
        let nobody = (phones.count() == Some(0))
            .then(|| muted(words::NO_PHONE_YET).debug_selector(|| "what to check".to_owned()));
        let accent = theme::accent(cx);
        let address = div()
            .debug_selector(|| "address".to_owned())
            .flex()
            .text_size(text_size * 1.4)
            .child(format!("{before}/"))
            .child(div().text_color(accent).child(code.to_owned()))
            .child("/");
        let left = div()
            .flex_1()
            .min_w_0()
            .child(muted(words::SCAN_OR_TYPE))
            .child(address)
            .children(nobody)
            .child(div().flex().child(hint(
                words::CHANGE_CODE_KEY,
                words::CHANGE_CODE.get(cx),
                cx,
            )));
        let panel = div()
            .debug_selector(|| "phones".to_owned())
            .flex_none()
            .flex()
            .items_center()
            .gap(text_size)
            .px(text_size)
            .pb(text_size)
            .bg(theme::surface(cx))
            .child(left)
            .children(phones.render_code(text_size * 9., window));
        Some(panel)
    }

    /// For whoever is about to choose a microphone, or thinks about the score.
    fn about_row(&self, cx: &App) -> Option<String> {
        match self.selected_choice(cx)? {
            Choice::Device(Kind::Microphone, _) => Some(words::WHEN_IT_LISTENS.get(cx).to_owned()),
            Choice::Score => {
                let [experimental, depends] = [words::EXPERIMENTAL, words::SCORE_DEPENDS];
                Some(format!("{}  {}", experimental.get(cx), depends.get(cx)))
            }
            Choice::CopyProgramCode => Some(words::CODE_IS_A_KEY.get(cx).to_owned()),
            choice => self
                .about_shared(&choice, cx)
                .map(|about| about.get(cx).to_owned()),
        }
    }

    /// More about the selected row than it has room for.
    fn about_choice(&self, cx: &App) -> Option<String> {
        let backup = self.backups.read(cx).hint();
        let about = self.about_row(cx);
        about.or_else(|| backup.map(|backup| backup.get(cx)))
    }

    /// What is wrong, and what there is to know about the selected row. Trouble goes first, unless the next Enter needs the
    /// other one.
    fn sentences(&self, cx: &App) -> [Option<String>; 2] {
        let trouble = self.trouble(cx);
        let must_know = matches!(self.host.read(cx).sharing(), SharingNow::Asking(_));
        let about = self.about_choice(cx);
        let about = about.filter(|_| trouble.is_none() || must_know);
        [trouble, about]
    }

    fn render_foot(&self, text_size: Pixels, cx: &App) -> impl IntoElement + use<> {
        let [trouble, about] = self.sentences(cx);
        let enter = match self.selected_choice(cx) {
            Some(Choice::Folder(_)) => words::REMOVE,
            _ => words::CHOOSE,
        };
        let remove = self
            .can_remove(cx)
            .then(|| hint(words::REMOVE_KEY, words::REMOVE.get(cx), cx));
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(trouble.map(|trouble| div().text_color(theme::danger(cx)).child(trouble)))
            .children(about.map(|about| div().text_color(theme::muted(cx)).child(about)))
            .child(
                hints(text_size)
                    .child(hint(words::ENTER_KEY, enter.get(cx), cx))
                    .children(remove)
                    .child(hint(words::ARROW_KEYS, words::CHANGE.get(cx), cx))
                    .child(hint(words::ESCAPE_KEY, words::BACK.get(cx), cx)),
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
    pub fn ends_of_rows(&self, cx: &App) -> Vec<[String; 2]> {
        let rows = self.choices(cx).into_iter();
        let rows = rows.map(|choice| self.describe(&choice, cx));
        rows.map(|line| [line.heading.to_owned(), line.status])
            .collect()
    }

    pub fn selected_end(&self, cx: &App) -> Option<String> {
        let choice = self.selected_choice(cx)?;
        Some(self.describe(&choice, cx).status)
    }

    pub fn selected_row(&self, cx: &App) -> Option<String> {
        self.rows(cx).into_iter().nth(self.selected.place())
    }

    pub fn about_selected(&self, cx: &App) -> Option<String> {
        let [_, about] = self.sentences(cx);
        about
    }

    pub fn plugins_page(&self) -> Option<Entity<PluginsPage>> {
        self.plugins_page.clone()
    }

    pub fn backups(&self) -> Entity<Backups> {
        self.backups.clone()
    }

    pub fn trouble_text(&self, cx: &App) -> Option<String> {
        self.trouble(cx)
    }
}
