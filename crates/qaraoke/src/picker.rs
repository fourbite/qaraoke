//! The screen for finding a song, with the queue beside it.

mod naming;
pub(crate) mod rows;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, PathPromptOptions, Pixels, Render,
    Subscription, Task, Window, div, prelude::*, px, relative,
};
use qaraoke_library::{News, Song, SongList};

use crate::{
    between_songs::Break,
    countdown,
    host::{Host, HostEvent},
    player::{Player, SongOn, Trouble},
    search_box::{Edited, SearchBox},
    system, theme, title_bar,
    words::{self, Text},
};
pub use naming::NameFieldChanged;
use naming::{Naming, QueueRow};
use rows::{Look, Part, Selection, hint, hint_in, hints, line_row, narrow, row, star, wide};

const RELEASES: &str = "https://github.com/fourbite/qaraoke/releases";

/// The part of the window that the queue takes.
const QUEUE_WIDTH: f32 = 0.32;

pub struct Picker {
    host: Entity<Host>,
    search: Entity<SearchBox>,
    player: Entity<Player>,
    /// The list that the keys act on.
    list: List,
    /// The songs that are shown, and that a search looks through.
    shown: SongList,
    /// Not while the lyrics are on another display and the keys are for them.
    has_keys: bool,
    results: Vec<Arc<Song>>,
    selected: Selection,
    /// The entry that is selected in the queue, which stays when others come and go.
    queued: Option<u64>,
    in_queue: Selection,
    /// Somebody says who sings a song of the queue.
    naming: Option<Naming>,
    skipped: Vec<Skipped>,
    in_skipped: Selection,
    notice: Option<Notice>,
    /// This version is another one than last time, and nobody has gone on since it says so.
    is_updated: bool,
    /// The last run did not end normally, and nobody typed or sang since.
    offers_report: bool,
    /// This run started without plugins, and somebody has to know that until they do something.
    is_without_plugins: bool,
    /// The break that goes on behind the picker.
    between_songs: Option<Entity<Break>>,
    /// A folder was added and its scan has not ended.
    is_adding: bool,
    /// The demo song is on its way to the library.
    adding_demo: Option<Task<()>>,
    /// The one at the start is not worth a word when it finds nothing, so the tests count them.
    #[cfg(test)]
    pub scans_finished: usize,
    _subscriptions: [Subscription; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum List {
    Songs,
    Queue,
    /// In the place of the songs.
    Skipped,
}

/// A file that is not a song for us.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Skipped {
    /// From the folder that the user added.
    path: String,
    reason: Text<String>,
}

/// One sentence for the user.
struct Notice {
    text: Text<String>,
    is_trouble: bool,
}

/// What the bar at the bottom says about a song.
struct Bar {
    title: String,
    /// How much of the line above it is bright, from 0 to 1.
    part: f32,
    text: String,
}

/// The user has chosen a song to sing now.
pub struct SongChosen;

impl EventEmitter<SongChosen> for Picker {}

impl Picker {
    pub fn new(
        host: Entity<Host>,
        search: Entity<SearchBox>,
        player: Entity<Player>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(&search, |this, _, _: &Edited, cx| this.search_again(cx)),
            cx.subscribe(&host, |this, _, event, cx| this.on_host(event, cx)),
            cx.observe(&host, |this, _, cx| this.follow_queue(cx)),
            cx.observe(&player, |_, _, cx| cx.notify()),
        ];
        Self {
            host,
            search,
            player,
            list: List::Songs,
            shown: SongList::default(),
            has_keys: true,
            results: Vec::new(),
            selected: Selection::default(),
            queued: None,
            in_queue: Selection::default(),
            naming: None,
            skipped: Vec::new(),
            in_skipped: Selection::default(),
            notice: None,
            is_updated: false,
            offers_report: false,
            is_without_plugins: false,
            between_songs: None,
            is_adding: false,
            adding_demo: None,
            #[cfg(test)]
            scans_finished: 0,
            _subscriptions: subscriptions,
        }
    }

    fn on_host(&mut self, event: &HostEvent, cx: &mut Context<Self>) {
        match event {
            HostEvent::SongsChanged => self.refresh(cx),
            HostEvent::News(news) => self.tell_news(news, cx),
            HostEvent::Failed { trouble, title } => {
                self.set_notice(words::failed(*trouble, title.as_deref()), true, cx);
            }
            HostEvent::Started => self.offer_report(false, cx),
            HostEvent::LibraryOpened
            | HostEvent::BroughtBack(_)
            | HostEvent::LibraryNotOpened
            | HostEvent::Ended
            | HostEvent::GuestWaits { .. }
            | HostEvent::WordsChanged
            | HostEvent::SingerForgotten(_)
            | HostEvent::SongSaved(_)
            | HostEvent::WordsNotRead => {}
        }
    }

    fn tell_news(&mut self, news: &News, cx: &mut Context<Self>) {
        #[cfg(test)]
        if let News::ScanFinished(_) = news {
            self.scans_finished += 1;
        }
        let (is_new, is_trouble) = match news {
            // The look for changes at every start is not worth a word when there are none.
            News::ScanFinished(progress) => {
                let was_adding = std::mem::take(&mut self.is_adding);
                (was_adding || progress.added > 0, false)
            }
            News::DatabaseReplaced(_) | News::NotSaved(_) => (true, true),
        };
        if is_new {
            self.set_notice(words::news(news), is_trouble, cx);
        }
    }

    /// Shows the next song while a break goes on.
    pub fn set_break(&mut self, between_songs: Option<Entity<Break>>, cx: &mut Context<Self>) {
        self.between_songs = between_songs;
        cx.notify();
    }

    pub fn set_has_keys(&mut self, has_keys: bool, cx: &mut Context<Self>) {
        if self.has_keys != has_keys {
            self.has_keys = has_keys;
            cx.notify();
        }
    }

    /// Says that something is done which has no place of its own on this screen.
    pub fn say(&mut self, text: Text<String>, cx: &mut Context<Self>) {
        self.set_notice(text, false, cx);
    }

    /// Says once what is new in this version.
    pub fn tell_update(&mut self, cx: &mut Context<Self>) {
        self.is_updated = true;
        cx.notify();
    }

    /// Opens the notes of this version. They are a page on the web, so this only happens when somebody asks.
    pub fn open_news(&mut self, cx: &mut Context<Self>) {
        cx.open_url(&format!("{RELEASES}/tag/v{}", system::VERSION));
    }

    fn go_on(&mut self) {
        self.notice = None;
        self.is_updated = false;
    }

    fn set_notice(&mut self, text: Text<String>, is_trouble: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text, is_trouble });
        cx.notify();
    }

    /// Says that the last run did not end normally, and which key reports that.
    pub fn offer_report(&mut self, offers: bool, cx: &mut Context<Self>) {
        self.offers_report = offers;
        self.is_without_plugins &= offers;
        cx.notify();
    }

    /// What there is to say when the last run did not end normally.
    fn about_last_run(&self) -> Option<Text<String>> {
        if self.is_without_plugins {
            Some(words::without_plugins(self.offers_report))
        } else {
            self.offers_report.then(words::did_not_close)
        }
    }

    /// Says what a key did with all plugins. What was said about them at the start is not so any more.
    pub fn say_about_plugins(&mut self, text: Text<String>, cx: &mut Context<Self>) {
        self.is_without_plugins &= self.host.read(cx).is_careful();
        self.say(text, cx);
    }

    /// Says that this run started without plugins, when it did.
    pub fn tell_without_plugins(&mut self, cx: &mut Context<Self>) {
        self.is_without_plugins = self.host.read(cx).is_careful();
        cx.notify();
    }

    /// Whoever types wants to see the songs.
    fn search_again(&mut self, cx: &mut Context<Self>) {
        self.end_naming(cx);
        self.go_on();
        self.offers_report = false;
        self.is_without_plugins = false;
        self.list = List::Songs;
        self.find(cx);
        self.selected.select(0);
        cx.notify();
    }

    fn find(&mut self, cx: &Context<Self>) {
        let text = self.search.read(cx).text();
        let host = self.host.read(cx);
        self.results = host.search_in(self.shown, text);
        // The songs that were found by their lyrics are behind all others, and show the line.
        let is_without = |song: &Arc<Song>| host.lyric_line(&song.path, text).is_none();
        let lines_from = self.results.partition_point(is_without);
        self.selected.set_lines_from(lines_from);
    }

    /// Shows another list of songs, with what somebody searches for now. A text that is left from the last
    /// search would hide most of the list.
    pub fn open_list(&mut self, list: SongList, cx: &mut Context<Self>) {
        self.end_naming(cx);
        if !self.search.read(cx).is_searching() {
            self.search.update(cx, SearchBox::clear);
        }
        self.shown = list;
        self.list = List::Songs;
        self.find(cx);
        self.selected.select(0);
        cx.notify();
    }

    /// Makes the selected song a favourite, or takes that away again.
    pub fn toggle_favourite(&mut self, cx: &mut Context<Self>) {
        let song = match self.list {
            List::Songs => self.selected_song().map(|song| song.path.clone()),
            List::Queue => {
                let waiting = self.host.read(cx).waiting();
                let entry = waiting.get(self.in_queue.place());
                entry.map(|entry| entry.path.clone())
            }
            List::Skipped => None,
        };
        if let Some(path) = song {
            self.host
                .update(cx, |host, cx| _ = host.toggle_favourite(&path, cx));
        }
    }

    /// Finds again after the library changed. The selection stays on its song, so that Enter never
    /// takes another one that came in between.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let song = self.selected_song().cloned();
        self.find(cx);
        let is_same = |other: &Arc<Song>| song.as_ref().is_some_and(|song| song.path == other.path);
        let place = self.results.iter().position(is_same);
        self.selected.follow(place, self.results.len());
        if self.list == List::Skipped {
            self.list_skipped(cx);
        }
        cx.notify();
    }

    fn selected_song(&self) -> Option<&Arc<Song>> {
        self.results.get(self.selected.place())
    }

    /// Keeps the selection on its entry. When that one is gone, the next one takes its place.
    fn follow_queue(&mut self, cx: &mut Context<Self>) {
        let waiting = self.host.read(cx).waiting();
        let is_same = |id| waiting.iter().position(|entry| Some(entry.id) == id);
        self.in_queue.follow(is_same(self.queued), waiting.len());
        self.queued = waiting.get(self.in_queue.place()).map(|entry| entry.id);
        if self.list == List::Queue && self.queued.is_none() {
            self.list = List::Songs;
        }
        self.follow_naming(cx);
        cx.notify();
    }

    fn list_skipped(&mut self, cx: &Context<Self>) {
        let host = self.host.read(cx);
        let skipped = host.skipped().map(|(path, code)| Skipped {
            path: in_folder(path, host.folders()),
            reason: words::reason(code),
        });
        self.skipped = skipped.collect();
        self.in_skipped.follow(None, self.skipped.len());
    }

    /// Moves the selection by some places, down when positive, and stops at both ends.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        match self.list {
            List::Songs => self.selected.move_by(by, self.results.len()),
            List::Skipped => self.in_skipped.move_by(by, self.skipped.len()),
            List::Queue => {
                let waiting = self.host.read(cx).waiting();
                self.in_queue.move_by(by, waiting.len());
                self.queued = waiting.get(self.in_queue.place()).map(|entry| entry.id);
            }
        }
        cx.notify();
    }

    /// Gives the keys to the queue, or back to the songs.
    pub fn switch_list(&mut self, cx: &mut Context<Self>) {
        self.list = match self.list {
            List::Songs if self.queued.is_some() => List::Queue,
            _ => List::Songs,
        };
        cx.notify();
    }

    /// Shows the skipped files in the place of the songs, or the songs again.
    pub fn toggle_skipped(&mut self, cx: &mut Context<Self>) {
        self.list = match self.list {
            List::Skipped => List::Songs,
            _ => List::Skipped,
        };
        self.list_skipped(cx);
        cx.notify();
    }

    /// Adds the selected song to the queue. In the queue, sings the selected one. Without any songs, sings
    /// the one that comes with the app.
    pub fn choose(&mut self, cx: &mut Context<Self>) {
        if self.list != List::Songs || self.offers_demo(cx) {
            return self.sing_selected(cx);
        }
        if let Some(path) = self.selected_song().map(|song| song.path.clone()) {
            self.song_was_chosen(cx);
            if self.host.update(cx, |host, cx| host.add(&path, cx)) {
                cx.emit(SongChosen);
            }
            let last = self.host.read(cx).waiting().len().saturating_sub(1);
            self.in_queue.show(last);
        }
    }

    pub fn sing_selected(&mut self, cx: &mut Context<Self>) {
        match (self.list, self.selected_song(), self.queued) {
            (List::Songs, Some(song), _) => {
                let path = song.path.clone();
                self.host.update(cx, |host, cx| host.sing(&path, cx));
            }
            (List::Queue, _, Some(id)) => {
                self.host.update(cx, |host, cx| host.sing_entry(id, cx));
            }
            _ if self.offers_demo(cx) => return self.sing_demo(cx),
            _ => return,
        }
        self.song_was_chosen(cx);
        cx.emit(SongChosen);
    }

    /// Nobody can choose a song yet, so there is one to begin with.
    fn offers_demo(&self, cx: &App) -> bool {
        self.list == List::Songs
            && self.results.is_empty()
            && self.empty_text(cx) == Some(words::NO_SONGS)
            && self.host.read(cx).is_silent()
    }

    fn sing_demo(&mut self, cx: &mut Context<Self>) {
        // A second press does not start it again.
        if self.adding_demo.is_some() {
            return;
        }
        let added = self.host.update(cx, |host, cx| host.add_demo(cx));
        self.adding_demo = Some(cx.spawn(async move |this, cx| {
            let path = added.await;
            let _ = this.update(cx, |this, cx| {
                this.adding_demo = None;
                this.host.update(cx, |host, cx| host.sing(&path, cx));
                this.song_was_chosen(cx);
                cx.emit(SongChosen);
            });
        }));
    }

    /// What is typed next is a new search.
    fn song_was_chosen(&mut self, cx: &mut Context<Self>) {
        self.go_on();
        self.search.update(cx, SearchBox::select_all);
        cx.notify();
    }

    /// Moves the selected song in the queue, down when positive.
    pub fn move_in_queue(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(id) = self.queued.filter(|_| self.list == List::Queue) {
            self.host.update(cx, |host, cx| host.move_by(id, by, cx));
        }
    }

    /// While somebody types a name, the key is about the names.
    pub fn remove_from_queue(&mut self, cx: &mut Context<Self>) {
        if self.naming.is_some() {
            self.delete_name(cx);
        } else if let Some(id) = self.queued.filter(|_| self.list == List::Queue) {
            self.host.update(cx, |host, cx| host.remove(id, cx));
        }
    }

    pub fn toggle_turns(&mut self, cx: &mut Context<Self>) {
        self.host.update(cx, Host::toggle_turns);
    }

    /// Asks for folders and adds them.
    pub fn ask_for_folder(&mut self, cx: &mut Context<Self>) {
        let folders = choose_folders(cx);
        cx.spawn(async move |this, cx| {
            if let Some(folders) = folders.await {
                let _ = this.update(cx, |this, cx| this.add_folders(&folders, cx));
            }
        })
        .detach();
    }

    fn add_folders(&mut self, folders: &[PathBuf], cx: &mut Context<Self>) {
        let host = self.host.read(cx);
        if host.has_library() {
            folders.iter().for_each(|folder| host.add_folder(folder));
            self.is_adding = true;
            self.notice = None;
            cx.notify();
        }
    }

    fn has_text(&self, cx: &App) -> bool {
        !self.search.read(cx).text().is_empty()
    }

    /// Goes one step back with the Esc key. Gives whether there was one here.
    pub fn go_back(&mut self, cx: &mut Context<Self>) -> bool {
        if self.list == List::Skipped {
            self.toggle_skipped(cx);
        } else if self.has_text(cx) {
            self.search.update(cx, SearchBox::clear);
        } else {
            return false;
        }
        true
    }

    /// What the Esc key does now, if anything.
    fn escape(&self, cx: &App) -> Option<Text> {
        if self.list == List::Skipped {
            Some(words::TO_SONGS)
        } else if self.has_text(cx) {
            Some(words::CLEAR_SEARCH)
        } else {
            let has_stage = self.player.read(cx).song().is_some() || self.between_songs.is_some();
            has_stage.then_some(words::TO_STAGE)
        }
    }
}

/// Asks the user for folders with songs. Gives `None` when they chose none.
pub(crate) fn choose_folders(cx: &App) -> impl Future<Output = Option<Vec<PathBuf>>> + use<> {
    let folders = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: true,
        prompt: Some(words::ADD_FOLDER.get(cx).into()),
    });
    async move { folders.await.ok()?.ok()? }
}

/// The path of a file as the user knows it, without what leads to their folder.
fn in_folder(path: &Path, folders: &[PathBuf]) -> String {
    let inside = folders
        .iter()
        .filter_map(|folder| path.strip_prefix(folder).ok());
    let shortest = inside.min_by_key(|inside| inside.as_os_str().len());
    shortest.unwrap_or(path).display().to_string()
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = title_bar::room(window);
        let text_size = theme::text_size(viewport);
        let songs = match self.list {
            List::Skipped => self.render_skipped(text_size, cx),
            _ => self.render_songs(text_size, cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background(cx))
            .text_color(theme::text(cx))
            .font(theme::text_font(cx))
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "search".to_owned())
                    .p(text_size)
                    .pr(countdown::corner(viewport))
                    .bg(theme::surface(cx))
                    .text_size(text_size * 1.5)
                    .child(self.search.clone()),
            )
            .children(self.render_lists(text_size, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(div().flex_1().min_w_0().py(text_size / 2.).child(songs))
                    .child(self.render_queue(text_size, cx)),
            )
            .children(self.render_bar(text_size, cx))
            .child(self.render_foot(text_size, cx))
    }
}

impl Picker {
    /// The names of the lists. Without any songs there is nothing to choose from.
    fn render_lists(
        &self,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        if self.empty_text(cx) == Some(words::NO_SONGS) && self.results.is_empty() {
            return None;
        }
        let names = SongList::ALL.map(|list| {
            let (id, name) = match list {
                SongList::All => ("list all", words::ALL),
                SongList::Favourites => ("list favourites", words::FAVOURITES),
                SongList::Lately => ("list lately", words::SUNG_LATELY),
                SongList::Most => ("list most", words::SUNG_MOST),
                SongList::Never => ("list never", words::NEVER_SUNG),
                SongList::LongAgo => ("list long ago", words::SUNG_LONG_AGO),
            };
            let color = if list == self.shown {
                theme::text(cx)
            } else {
                theme::muted(cx)
            };
            let name = div().text_color(color).child(name.get(cx));
            clickable(id, name, cx, move |this, cx| this.open_list(list, cx))
        });
        let row = div().flex_none().flex().gap(text_size * 1.5);
        Some(row.px(text_size).pt(text_size / 2.).children(names))
    }

    /// The star of a row, or the room for it.
    fn star(&self, path: &Path, look: Look, text_size: Pixels, cx: &App) -> gpui::Div {
        let is_favourite = self.host.read(cx).is_favourite(path);
        star(
            text_size,
            is_favourite.then(|| look.color(theme::accent(cx), cx)),
        )
    }

    fn render_songs(&self, text_size: Pixels, cx: &Context<Self>) -> AnyElement {
        if self.results.is_empty() {
            return self.render_no_songs(text_size, cx).into_any_element();
        }
        let row = move |this: &Self, place, part, cx: &Context<Self>| {
            this.song_row(place, part, text_size, cx)
        };
        self.selected
            .render_parts("song", self.results.len(), cx, row)
    }

    fn song_row(&self, place: usize, part: Part, text_size: Pixels, cx: &Context<Self>) -> Row {
        let song = &self.results[place];
        let look = Look::new(
            place == self.selected.place(),
            self.has_keys && self.list == List::Songs,
        );
        let title = if song.is_available {
            theme::text(cx)
        } else {
            theme::muted(cx)
        };
        let click = |this: &mut Self, place, cx: &mut Context<Self>| {
            this.end_naming(cx);
            this.list = List::Songs;
            this.selected.select(place);
            cx.notify();
        };
        if part == Part::Line {
            let text = self.search.read(cx).text();
            let line = self.host.read(cx).lyric_line(&song.path, text);
            let line = line.unwrap_or_default().to_owned();
            return line_row(place, look, text_size, cx, click, Self::sing_selected)
                .child(wide(line, look.color(theme::muted(cx), cx)));
        }
        let artist = song.artist.clone().unwrap_or_default();
        row(place, look, text_size, cx, click, Self::sing_selected)
            .child(wide(song.title.clone(), look.color(title, cx)))
            .child(narrow(artist, 0.35, look.color(theme::muted(cx), cx)))
            .child(self.star(&song.path, look, text_size, cx))
    }

    fn render_skipped(&self, text_size: Pixels, cx: &Context<Self>) -> AnyElement {
        if self.skipped.is_empty() {
            return empty_list(text_size)
                .child(words::NOTHING_SKIPPED.get(cx))
                .into_any_element();
        }
        let row = move |this: &Self, place, cx: &Context<Self>| {
            let look = Look::new(place == this.in_skipped.place(), this.has_keys);
            let click = |this: &mut Self, place, cx: &mut Context<Self>| {
                this.in_skipped.select(place);
                cx.notify();
            };
            let Skipped { path, reason } = &this.skipped[place];
            row(place, look, text_size, cx, click, |_, _| {})
                .child(wide(path.clone(), look.color(theme::text(cx), cx)))
                .child(narrow(
                    reason.get(cx),
                    0.5,
                    look.color(theme::muted(cx), cx),
                ))
        };
        self.in_skipped
            .render("skipped", self.skipped.len(), cx, row)
    }

    fn render_queue(&self, text_size: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        let length = self.host.read(cx).waiting().len();
        let row = move |this: &Self, row, cx: &Context<Self>| match this.queue_row_at(row, cx) {
            QueueRow::Entry(place) if this.is_naming(place, cx) => {
                this.naming_row(row, place, text_size, cx)
            }
            QueueRow::Entry(place) => this.queue_row(row, place, text_size, cx),
            QueueRow::Name(name) => this.name_row(row, name, text_size, cx),
        };
        let queue = match length {
            0 => div()
                .px(text_size)
                .text_color(theme::muted(cx))
                .child(words::EMPTY_QUEUE.get(cx))
                .into_any_element(),
            _ => {
                let rows = length + self.names_shown(cx);
                self.in_queue.render("queued", rows, cx, row)
            }
        };
        div()
            .debug_selector(|| "queue".to_owned())
            .flex_none()
            .w(relative(QUEUE_WIDTH))
            .flex()
            .flex_col()
            .py(text_size / 2.)
            .border_l_1()
            .border_color(theme::surface(cx))
            .child(
                div()
                    .flex_none()
                    .px(text_size)
                    .py(text_size / 4.)
                    .flex()
                    .gap(text_size)
                    .text_color(theme::muted(cx))
                    .child(words::QUEUE.get(cx))
                    .when(self.host.read(cx).takes_turns(), |head| {
                        let turns = div().debug_selector(|| "turns".to_owned());
                        let turns = turns.truncate().text_color(theme::accent(cx));
                        head.child(turns.child(words::TAKE_TURNS.get(cx)))
                    }),
            )
            .child(div().flex_1().min_h_0().child(queue))
    }

    /// The row can be further down than the place in the queue, because names can be above it.
    fn queue_row(
        &self,
        row_place: usize,
        place: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> Row {
        let host = self.host.read(cx);
        let entry = &host.waiting()[place];
        let path = &entry.path;
        let singer = entry.singer.clone();
        let has_keys = self.has_keys && self.list == List::Queue;
        let look = Look::new(has_keys && place == self.in_queue.place(), has_keys);
        // A song that is away or not in the library any more is less bright, as in the songs.
        let title = match host.song(path) {
            Some(song) if song.is_available => theme::text(cx),
            _ => theme::muted(cx),
        };
        let click = move |this: &mut Self, _, cx: &mut Context<Self>| {
            this.end_naming(cx);
            this.list = List::Queue;
            this.in_queue.select(place);
            // Takes the entry in this place.
            this.move_selection(0, cx);
        };
        row(row_place, look, text_size, cx, click, Self::sing_selected)
            .child(number(place, look, cx))
            .children(singer.map(|singer| {
                let singer = div().flex_none().truncate().child(singer);
                singer
                    .max_w(relative(0.4))
                    .text_color(look.color(theme::accent(cx), cx))
            }))
            .child(wide(host.title(path), look.color(title, cx)))
            .child(self.star(path, look, text_size, cx))
    }

    fn render_no_songs(&self, text_size: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        let text = self.empty_text(cx);
        empty_list(text_size)
            .children(text.map(|text| text.get(cx)))
            .when(self.offers_demo(cx), |list| {
                let key = hint_in(
                    words::ENTER_KEY,
                    words::TRY_DEMO.get(cx),
                    theme::background(cx),
                );
                let demo = clickable("sing demo", key, cx, Picker::sing_demo);
                // It looks like a selected song, because Enter sings it.
                list.child(
                    demo.px(text_size)
                        .py(text_size / 4.)
                        .bg(theme::accent(cx))
                        .text_color(theme::background(cx)),
                )
            })
            .when(text == Some(words::NO_SONGS), |list| {
                list.child(add_folder_hint(cx))
            })
            // The song may be in the library and not in this list.
            .when(self.has_text(cx) && self.shown != SongList::All, |list| {
                let key = hint(words::ALL_KEY, words::ALL.get(cx), cx);
                let all = |this: &mut Picker, cx: &mut Context<Picker>| {
                    this.open_list(SongList::All, cx);
                };
                list.child(clickable("search all", key, cx, all))
            })
    }

    /// What to say when there is no song to show. Nothing while the library opens or a scan runs,
    /// because the first songs may be there in a moment.
    fn empty_text(&self, cx: &App) -> Option<Text> {
        let host = self.host.read(cx);
        if self.has_text(cx) {
            return Some(words::NOTHING_FOUND);
        }
        match self.shown {
            _ if !host.has_library() => None,
            SongList::Never if host.has_songs() => Some(words::ALL_SUNG),
            SongList::All | SongList::Never => {
                host.scan_progress().is_none().then_some(words::NO_SONGS)
            }
            SongList::LongAgo => Some(words::NONE_LONG_AGO),
            // They wait for their songs, which are not in the library now.
            SongList::Favourites if host.has_favourites() => Some(words::SONGS_GONE),
            SongList::Lately | SongList::Most if host.has_history() => Some(words::SONGS_GONE),
            SongList::Favourites => Some(words::NO_FAVOURITES),
            SongList::Lately | SongList::Most => Some(words::NOTHING_SUNG),
        }
    }

    /// The song that goes on while someone looks for the next one, or the one that starts soon.
    fn bar(&self, cx: &mut Context<Self>) -> Option<Bar> {
        if let Some(between_songs) = &self.between_songs {
            let between_songs = between_songs.read(cx);
            let host = self.host.read(cx);
            // The count waits for this one, which may be another song than the next of the queue.
            if let Some(title) = host.opening_title() {
                return Some(Bar {
                    title,
                    part: 0.,
                    text: words::OPENING.get(cx).to_owned(),
                });
            }
            return Some(Bar {
                title: host.title(&host.next_song()?.path),
                part: between_songs.part(),
                text: if between_songs.is_waiting() {
                    words::WAITING.get(cx).to_owned()
                } else {
                    words::starts_in(between_songs.seconds_left()).get(cx)
                },
            });
        }
        let position = self.player.update(cx, |player, _| player.place().position);
        let player = self.player.read(cx);
        let SongOn {
            title,
            length,
            is_playing,
            ..
        } = player.song()?;
        let part = position.as_secs_f32() / length.as_secs_f32().max(f32::MIN_POSITIVE);
        let is_heard = *is_playing && player.trouble().is_none();
        Some(Bar {
            title: title.clone(),
            part: part.min(1.),
            text: words::place(position, *length, is_heard).get(cx),
        })
    }

    fn render_bar(
        &self,
        text_size: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let Bar { title, part, text } = self.bar(cx)?;
        Some(
            div()
                .flex_none()
                .bg(theme::surface(cx))
                .debug_selector(|| "song on".to_owned())
                .child(div().h(px(4.)).w(relative(part)).bg(theme::accent(cx)))
                .child(
                    div()
                        .flex()
                        .gap(text_size)
                        .px(text_size)
                        .py(text_size / 4.)
                        .child(div().flex_1().min_w_0().truncate().child(title))
                        .child(div().flex_none().text_color(theme::muted(cx)).child(text)),
                ),
        )
    }

    fn render_foot(&self, text_size: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(self.about_last_run().map(|text| {
                let line = div().debug_selector(|| "last run".to_owned());
                line.child(text.get(cx))
            }))
            .children(self.render_notice(cx))
            .child(
                hints(text_size)
                    .children(
                        self.hints(cx)
                            .into_iter()
                            .map(|(key, does)| hint(key, does.get(cx), cx)),
                    )
                    .when(self.tells_update(cx), |foot| {
                        let key = hint(words::NEWS_KEY, words::WHAT_IS_NEW.get(cx), cx);
                        foot.child(clickable("news", key, cx, Picker::open_news))
                    })
                    .when(self.is_quiet(cx) && !self.results.is_empty(), |foot| {
                        // Without songs, the empty list says how to add some.
                        foot.child(hint(words::FAVOURITE_KEY, words::FAVOURITES.get(cx), cx))
                            .child(add_folder_hint(cx))
                            .child(hint(words::SETTINGS_KEY, words::SETTINGS.get(cx), cx))
                    })
                    .when(self.offers_taps(cx), |foot| {
                        foot.child(hint(words::PUT_WORDS_KEY, words::PUT_WORDS.get(cx), cx))
                    })
                    .when(self.offers_lists(cx), |foot| {
                        foot.child(hint(words::LIST_KEYS, words::LISTS.get(cx), cx))
                    })
                    .when(self.offers_skipped(cx), |foot| {
                        let key = hint(words::SKIPPED_KEY, words::SKIPPED.get(cx), cx);
                        foot.child(clickable("show skipped", key, cx, Picker::toggle_skipped))
                    })
                    .children(self.busy_text(cx).map(|text| {
                        div()
                            .debug_selector(|| "busy".to_owned())
                            .ml_auto()
                            .max_w_full()
                            .truncate()
                            .text_color(theme::muted(cx))
                            .child(text)
                    })),
            )
    }

    /// The keys that do something now, the most useful one first.
    fn hints(&self, cx: &App) -> Vec<(&'static str, Text)> {
        if !self.has_keys {
            return self.stage_hints(cx);
        }
        if let Some(naming) = &self.naming {
            return naming.hints();
        }
        let next = self.host.read(cx).is_silent() && self.queued.is_some();
        let next = next.then_some((words::NEXT_KEY, words::SING_QUEUE));
        let escape = self.escape(cx).map(|does| (words::ESCAPE_KEY, does));
        let mut hints = Vec::from_iter(next);
        hints.extend_from_slice(match self.list {
            List::Songs => self.song_hints(cx),
            List::Queue => &[
                (words::ENTER_KEY, words::SING_NOW),
                (words::MOVE_KEYS, words::MOVE),
                (words::NAME_KEY, words::WHO_SINGS),
                (words::TURNS_KEY, words::TAKE_TURNS),
                (words::REMOVE_KEY, words::REMOVE),
                (words::TAB_KEY, words::SONGS),
            ],
            List::Skipped => &[],
        });
        hints.extend(escape);
        hints
    }

    /// The keys of the stage, or of the break, which are on another display.
    fn stage_hints(&self, cx: &App) -> Vec<(&'static str, Text)> {
        let back = (words::ESCAPE_KEY, words::TO_SONGS);
        let Some(between_songs) = &self.between_songs else {
            return vec![
                (words::SPACE_KEY, words::PAUSE),
                (words::KEY_KEYS, words::CHANGE_KEY),
                (words::SONG_SETTINGS_KEY, words::SONG_SETTINGS),
                back,
            ];
        };
        let wait = Break::wait_hint(between_songs.read(cx).is_waiting());
        vec![(words::ENTER_KEY, words::START_NOW), wait, back]
    }

    fn song_hints(&self, cx: &App) -> &'static [(&'static str, Text)] {
        const KEYS: [(&str, Text); 3] = [
            (words::ENTER_KEY, words::ADD_TO_QUEUE),
            (words::SING_NOW_KEY, words::SING_NOW),
            (words::TAB_KEY, words::QUEUE),
        ];
        let first = if self.results.is_empty() { 2 } else { 0 };
        let last = if self.queued.is_some() { 3 } else { 2 };
        if first == 0 && self.host.read(cx).is_idle() {
            &[(words::ENTER_KEY, words::SING_NOW)]
        } else {
            &KEYS[first..last]
        }
    }

    /// Nobody sings or waits yet, so there is room to say more.
    fn is_quiet(&self, cx: &App) -> bool {
        self.list == List::Songs && self.host.read(cx).is_idle()
    }

    /// Also for somebody who has only files without words, and so no songs. Without sound, there is nothing to hear.
    fn offers_taps(&self, cx: &App) -> bool {
        let has_sound = self.player.read(cx).trouble().is_none();
        self.is_quiet(cx) && has_sound && self.host.read(cx).has_library()
    }

    /// Also in an empty list, where no other key does something.
    fn offers_lists(&self, cx: &App) -> bool {
        (self.shown != SongList::All || !self.results.is_empty()) && self.is_quiet(cx)
    }

    /// Only while the line about the new version is there.
    fn tells_update(&self, cx: &App) -> bool {
        let is_trouble = self.said(cx).is_some_and(|(_, is_trouble)| is_trouble);
        self.is_updated && !is_trouble
    }

    fn offers_skipped(&self, cx: &App) -> bool {
        // After trouble, the row is full of more useful keys.
        let is_trouble = self.said(cx).is_some_and(|(_, is_trouble)| is_trouble);
        let has_news = self.notice.is_some() && !is_trouble;
        let has_room = self.is_quiet(cx) || (self.list == List::Songs && has_news);
        self.has_keys && has_room && self.host.read(cx).skipped().next().is_some()
    }

    /// What goes on in the background. A song that opens matters more than a scan.
    fn busy_text(&self, cx: &App) -> Option<String> {
        let host = self.host.read(cx);
        let opening = host.opening_title().map(|title| words::opening(&title));
        let text = opening.or_else(|| host.scan_progress().map(words::scanning));
        text.map(|text| text.get(cx))
    }

    fn render_notice(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let (text, is_trouble) = self.said(cx)?;
        let color = if is_trouble {
            theme::danger(cx)
        } else {
            theme::text(cx)
        };
        Some(div().text_color(color).child(text))
    }

    /// The sentence for the user, and whether it is about trouble.
    fn said(&self, cx: &App) -> Option<(String, bool)> {
        let host = self.host.read(cx);
        if let Some(error) = host.library_trouble() {
            return Some((words::library_trouble(error).get(cx).to_owned(), true));
        }
        let trouble = self.player.read(cx).trouble();
        // Whoever sings now has to know this first.
        if trouble == Some(Trouble::OutputLost) {
            return Some((words::trouble(Trouble::OutputLost).get(cx), true));
        }
        let notice = self.notice.as_ref();
        let has_trouble = notice.is_some_and(|notice| notice.is_trouble);
        if self.is_updated && !has_trouble {
            return Some((words::updated(system::VERSION).get(cx), false));
        }
        if let Some(notice) = notice {
            return Some((notice.text.get(cx), notice.is_trouble));
        }
        // Without sound nobody can sing, so this stays until there is some. The library knows where
        // the sounds are, so there is nothing to say before it is open.
        let trouble = trouble.filter(|_| host.has_library())?;
        Some((words::trouble(trouble).get(cx), true))
    }
}

type Row = gpui::Stateful<gpui::Div>;

/// The number in front of a song of the queue.
fn number(place: usize, look: Look, cx: &App) -> gpui::Div {
    div()
        .flex_none()
        .text_color(look.color(theme::muted(cx), cx))
        .child((place + 1).to_string())
}

fn empty_list(text_size: Pixels) -> gpui::Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(text_size)
        .px(text_size)
        .text_center()
}

fn add_folder_hint(cx: &Context<Picker>) -> Row {
    let key = hint(words::ADD_FOLDER_KEY, words::ADD_FOLDER.get(cx), cx);
    clickable("add folder", key, cx, Picker::ask_for_folder)
}

fn clickable(
    name: &'static str,
    hint: impl IntoElement,
    cx: &Context<Picker>,
    act: impl Fn(&mut Picker, &mut Context<Picker>) + 'static,
) -> Row {
    div()
        .id(name)
        .debug_selector(|| name.to_owned())
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| act(this, cx)))
        .child(hint)
}

/// What the tests of the window look at.
#[cfg(test)]
impl Picker {
    pub fn titles(&self) -> Vec<String> {
        self.results.iter().map(|song| song.title.clone()).collect()
    }

    /// The line below each song that has one.
    pub fn lines(&self, cx: &App) -> Vec<Option<String>> {
        let (host, text) = (self.host.read(cx), self.search.read(cx).text());
        let songs = self.results.iter();
        let lines = songs.map(|song| host.lyric_line(&song.path, text));
        lines.map(|line| line.map(str::to_owned)).collect()
    }

    pub fn last_run_text(&self) -> Option<Text<String>> {
        self.about_last_run()
    }

    pub fn offers_report(&self) -> bool {
        self.offers_report
    }

    pub fn shown_list(&self) -> SongList {
        self.shown
    }

    pub fn selected_title(&self) -> Option<String> {
        self.selected_song().map(|song| song.title.clone())
    }

    pub fn skipped_files(&self) -> Option<Vec<(String, Text<String>)>> {
        let skipped = self.skipped.iter();
        let files = skipped.map(|file| (file.path.clone(), file.reason.clone()));
        (self.list == List::Skipped).then(|| files.collect())
    }

    pub fn notice_text(&self, cx: &App) -> Option<String> {
        self.notice.as_ref().map(|notice| notice.text.get(cx))
    }

    pub fn has_trouble(&self) -> bool {
        self.notice.as_ref().is_some_and(|notice| notice.is_trouble)
    }

    pub fn are_all_away(&self) -> bool {
        self.results.iter().all(|song| !song.is_available)
    }

    /// What it says at the bottom: the sentence, the keys, and what goes on in the background.
    pub fn foot(&self, cx: &App) -> (Option<(String, bool)>, Vec<Text>, Option<String>) {
        let hints = self.hints(cx).into_iter().map(|(_, does)| does);
        (self.said(cx), hints.collect(), self.busy_text(cx))
    }

    pub fn bar_texts(&self, cx: &mut Context<Self>) -> Option<(String, String)> {
        self.bar(cx).map(|bar| (bar.title, bar.text))
    }

    pub fn bar_part(&self, cx: &mut Context<Self>) -> Option<f32> {
        self.bar(cx).map(|bar| bar.part)
    }

    pub fn empty_list_text(&self, cx: &App) -> Option<Text> {
        self.empty_text(cx)
    }
}
