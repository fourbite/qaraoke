//! The screen for finding a song.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use gpui::{
    App, AppContext, ClickEvent, Context, Entity, EventEmitter, PathPromptOptions, Pixels, Render,
    ScrollStrategy, Subscription, Task, UniformListScrollHandle, Window, div, prelude::*, px,
    relative, uniform_list,
};
use qaraoke_library::{Library, News, OpenError, Song};

use crate::{
    player::{Player, SongOn},
    reader::Reader,
    search_box::{Edited, SearchBox},
    theme, words,
};

/// The shortest time between two looks at what a scan found. Thousands of songs come one by one, and
/// putting them in order for each would leave no time for the keys.
const NEWS_PAUSE: Duration = Duration::from_millis(100);

pub struct Picker {
    library: Option<Library>,
    search: Entity<SearchBox>,
    player: Entity<Player>,
    results: Vec<Arc<Song>>,
    selected: usize,
    list: UniformListScrollHandle,
    notice: Option<Notice>,
    /// A folder was added and its scan has not ended.
    is_adding: bool,
    _library_news: Task<()>,
    _subscriptions: [Subscription; 3],
}

/// One sentence for the user.
struct Notice {
    text: String,
    is_trouble: bool,
}

pub enum PickerEvent {
    LibraryOpened,
    Sing {
        path: PathBuf,
        encoding: Option<String>,
    },
}

impl EventEmitter<PickerEvent> for Picker {}

impl Picker {
    /// Opens the library in `data_folder`, in the background.
    pub fn new(
        data_folder: PathBuf,
        search: Entity<SearchBox>,
        player: Entity<Player>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subscriptions = [
            cx.subscribe(&search, |this, _, _: &Edited, cx| this.search_again(cx)),
            cx.observe(&player, |_, _, cx| cx.notify()),
            // Dropping the library saves what is not saved yet.
            cx.on_app_quit(|this, _| {
                this.library = None;
                async {}
            }),
        ];
        Self {
            library: None,
            search,
            player,
            results: Vec::new(),
            selected: 0,
            list: UniformListScrollHandle::new(),
            notice: None,
            is_adding: false,
            _library_news: Self::open_library(data_folder, cx),
            _subscriptions: subscriptions,
        }
    }

    fn open_library(data_folder: PathBuf, cx: &Context<Self>) -> Task<()> {
        // One signal is enough, however many things are new.
        let (signal, news) = async_channel::bounded(1);
        let opened = cx.background_spawn(async move {
            Library::open(&data_folder, Reader::default(), move || {
                let _ = signal.try_send(());
            })
        });
        cx.spawn(async move |this, cx| {
            let library = opened.await;
            let _ = this.update(cx, |this, cx| this.library_opened(library, cx));
            while let Ok(()) = news.recv().await {
                if this.update(cx, Self::take_news).is_err() {
                    return;
                }
                cx.background_executor().timer(NEWS_PAUSE).await;
            }
        })
    }

    fn library_opened(&mut self, library: Result<Library, OpenError>, cx: &mut Context<Self>) {
        match library {
            Ok(library) => {
                // Also finishes a first scan that was cut short when the app closed.
                library.scan();
                self.library = Some(library);
                self.refresh(cx);
                cx.emit(PickerEvent::LibraryOpened);
            }
            Err(error) => self.say_trouble(words::library_trouble(&error).to_owned(), cx),
        }
    }

    fn take_news(&mut self, cx: &mut Context<Self>) {
        let news = self.library.as_mut().map(Library::update);
        for news in news.unwrap_or_default() {
            let text = words::news(&news);
            match news {
                // The look for changes at every start is not worth a word when there are none.
                News::ScanFinished(progress) => {
                    if std::mem::take(&mut self.is_adding) || progress.added > 0 {
                        self.say(text, cx);
                    }
                }
                News::DatabaseReplaced(_) | News::NotSaved(_) => self.say_trouble(text, cx),
            }
        }
        self.refresh(cx);
    }

    pub fn say(&mut self, text: String, cx: &mut Context<Self>) {
        self.set_notice(text, false, cx);
    }

    pub fn say_trouble(&mut self, text: String, cx: &mut Context<Self>) {
        self.set_notice(text, true, cx);
    }

    fn set_notice(&mut self, text: String, is_trouble: bool, cx: &mut Context<Self>) {
        self.notice = Some(Notice { text, is_trouble });
        cx.notify();
    }

    pub fn clear_notice(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        cx.notify();
    }

    pub fn setting(&self, name: &str) -> Option<&str> {
        self.library.as_ref()?.setting(name)
    }

    pub fn set_setting(&mut self, name: &str, value: &str) {
        if let Some(library) = &mut self.library {
            library.set_setting(name, value);
        }
    }

    fn search_again(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.find(cx);
        self.select(0, cx);
    }

    fn find(&mut self, cx: &Context<Self>) {
        let library = self.library.as_ref();
        let results = library.map(|library| library.search(self.search.read(cx).text()));
        self.results = results.unwrap_or_default();
    }

    /// Finds again after the library changed. The selection stays on its song, so that Enter never
    /// takes another one that came in between.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let song = self.results.get(self.selected).cloned();
        self.find(cx);
        let is_same = |other: &Arc<Song>| song.as_ref().is_some_and(|song| song.path == other.path);
        let place = self.results.iter().position(is_same);
        let last = self.results.len().saturating_sub(1);
        let place = place.unwrap_or(self.selected.min(last));
        if place != self.selected {
            self.select(place, cx);
        }
        cx.notify();
    }

    fn select(&mut self, place: usize, cx: &mut Context<Self>) {
        self.selected = place;
        self.list.scroll_to_item(place, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Moves the selection by some places, down when positive, and stops at both ends.
    pub fn move_selection(&mut self, by: isize, cx: &mut Context<Self>) {
        let last = self.results.len().saturating_sub(1);
        self.select(self.selected.saturating_add_signed(by).min(last), cx);
    }

    pub fn sing_selected(&mut self, cx: &mut Context<Self>) {
        if let (Some(song), Some(library)) = (self.results.get(self.selected), &self.library) {
            let path = song.path.clone();
            let encoding = library.song_settings(&path).encoding;
            self.clear_notice(cx);
            cx.emit(PickerEvent::Sing { path, encoding });
        }
    }

    /// Asks for folders and adds them.
    pub fn ask_for_folder(&mut self, cx: &mut Context<Self>) {
        let folders = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: Some(words::ADD_FOLDER.into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(folders))) = folders.await {
                let _ = this.update(cx, |this, cx| this.add_folders(&folders, cx));
            }
        })
        .detach();
    }

    fn add_folders(&mut self, folders: &[PathBuf], cx: &mut Context<Self>) {
        if let Some(library) = &self.library {
            let folders = folders.iter().map(PathBuf::as_path);
            folders.for_each(|folder: &Path| library.add_folder(folder));
            self.is_adding = true;
            self.clear_notice(cx);
        }
    }
}

impl Render for Picker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text_size = theme::text_size(window.viewport_size());
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme::background())
            .text_color(theme::text())
            .font_family(theme::FONT)
            .text_size(text_size)
            .line_height(relative(theme::LINE_HEIGHT))
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "search".to_owned())
                    .p(text_size)
                    .bg(theme::surface())
                    .text_size(text_size * 1.5)
                    .child(self.search.clone()),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .py(text_size / 2.)
                    .child(self.render_songs(text_size, cx)),
            )
            .children(self.render_song_on(text_size, cx))
            .child(self.render_foot(text_size, cx))
    }
}

impl Picker {
    fn render_songs(&self, text_size: Pixels, cx: &Context<Self>) -> gpui::AnyElement {
        if self.results.is_empty() {
            return self.render_no_songs(text_size, cx).into_any_element();
        }
        let render_rows = cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .map(|place| this.render_row(place, text_size, cx))
                .collect::<Vec<_>>()
        });
        uniform_list("songs", self.results.len(), render_rows)
            .track_scroll(&self.list)
            .size_full()
            .into_any_element()
    }

    fn render_no_songs(&self, text_size: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        let text = self.empty_text(cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(text_size)
            .px(text_size)
            .text_center()
            .children(text)
            .when(text == Some(words::NO_SONGS), |list| {
                list.child(add_folder_hint(cx))
            })
    }

    /// What to say when there is no song to show. Nothing while the library opens or a scan runs,
    /// because the first songs may be there in a moment.
    fn empty_text(&self, cx: &App) -> Option<&'static str> {
        let is_scanning = |library: &Library| library.scan_progress().is_some();
        if self.has_text(cx) {
            Some(words::NOTHING_FOUND)
        } else if self.library.as_ref().is_none_or(is_scanning) {
            None
        } else {
            Some(words::NO_SONGS)
        }
    }

    fn has_text(&self, cx: &App) -> bool {
        !self.search.read(cx).text().is_empty()
    }

    fn render_row(
        &self,
        place: usize,
        text_size: Pixels,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let song = &self.results[place];
        let is_selected = place == self.selected;
        let (title, artist) = if is_selected {
            (theme::background(), theme::background())
        } else if song.is_available {
            (theme::text(), theme::muted())
        } else {
            (theme::muted(), theme::muted())
        };
        div()
            .id(place)
            .debug_selector(|| format!("song {place}"))
            .w_full()
            .flex()
            .gap(text_size)
            .px(text_size)
            .py(text_size / 4.)
            .when(is_selected, |row| row.bg(theme::accent()))
            .on_click(cx.listener(move |this, click: &ClickEvent, _, cx| {
                this.select(place, cx);
                if click.click_count() == 2 {
                    this.sing_selected(cx);
                }
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(title)
                    .child(song.title.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .w(relative(0.35))
                    .truncate()
                    .text_color(artist)
                    .child(song.artist.clone().unwrap_or_default()),
            )
    }

    /// The song that goes on while someone looks for the next one.
    fn render_song_on(
        &self,
        text_size: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let position = self.player.update(cx, |player, _| player.place().position);
        let player = self.player.read(cx);
        let SongOn {
            title,
            length,
            is_playing,
            ..
        } = player.song()?;
        let part = position.as_secs_f32() / length.as_secs_f32().max(f32::MIN_POSITIVE);
        let time = words::place(position, *length, *is_playing);
        Some(
            div()
                .flex_none()
                .bg(theme::surface())
                .debug_selector(|| "song on".to_owned())
                .child(
                    div()
                        .h(px(4.))
                        .w(relative(part.min(1.)))
                        .bg(theme::accent()),
                )
                .child(
                    div()
                        .flex()
                        .gap(text_size)
                        .px(text_size)
                        .py(text_size / 4.)
                        .child(div().flex_1().min_w_0().truncate().child(title.clone()))
                        .child(div().flex_none().text_color(theme::muted()).child(time)),
                ),
        )
    }

    fn render_foot(&self, text_size: Pixels, cx: &Context<Self>) -> impl IntoElement + use<> {
        let scanning = self.library.as_ref().and_then(Library::scan_progress);
        div()
            .flex_none()
            .debug_selector(|| "foot".to_owned())
            .px(text_size)
            .py(text_size / 2.)
            .children(self.render_notice(cx))
            .child(
                div()
                    .flex()
                    .gap(text_size)
                    // Without songs, the empty list says how to add some.
                    .when(!self.results.is_empty(), |foot| {
                        foot.child(hint(words::ENTER_KEY, words::SING_NOW))
                            .child(add_folder_hint(cx))
                    })
                    .children(self.escape(cx).map(|does| hint(words::ESCAPE_KEY, does)))
                    .child(div().flex_1())
                    .children(scanning.map(|progress| {
                        div()
                            .text_color(theme::muted())
                            .child(words::scanning(progress))
                    })),
            )
    }

    /// What the Esc key does now, if anything.
    fn escape(&self, cx: &App) -> Option<&'static str> {
        if self.has_text(cx) {
            return Some(words::CLEAR_SEARCH);
        }
        self.player.read(cx).song().map(|_| words::TO_STAGE)
    }

    fn render_notice(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let notice = self.notice.as_ref();
        let notice = notice.map(|notice| (notice.text.clone(), notice.is_trouble));
        // Without sound nobody can sing, so this stays until there is some.
        let trouble = self.player.read(cx).trouble();
        let (text, is_trouble) = notice.or(trouble.map(|it| (words::trouble(it), true)))?;
        let color = if is_trouble {
            theme::danger()
        } else {
            theme::text()
        };
        Some(div().text_color(color).child(text))
    }
}

fn add_folder_hint(cx: &Context<Picker>) -> impl IntoElement + use<> {
    div()
        .id("add-folder")
        .debug_selector(|| "add folder".to_owned())
        .cursor_pointer()
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.ask_for_folder(cx)))
        .child(hint(words::ADD_FOLDER_KEY, words::ADD_FOLDER))
}

fn hint(key: &'static str, does: &'static str) -> impl IntoElement {
    div()
        .flex()
        .gap_2()
        .child(key)
        .child(div().text_color(theme::muted()).child(does))
}

/// What the tests of the window look at.
#[cfg(test)]
impl Picker {
    pub fn has_library(&self) -> bool {
        self.library.is_some()
    }

    pub fn titles(&self) -> Vec<String> {
        self.results.iter().map(|song| song.title.clone()).collect()
    }

    pub fn selected_title(&self) -> Option<String> {
        let song = self.results.get(self.selected)?;
        Some(song.title.clone())
    }

    pub fn notice_text(&self) -> Option<String> {
        self.notice.as_ref().map(|notice| notice.text.clone())
    }

    pub fn has_trouble(&self) -> bool {
        self.notice.as_ref().is_some_and(|notice| notice.is_trouble)
    }

    pub fn are_all_away(&self) -> bool {
        self.results.iter().all(|song| !song.is_available)
    }

    /// What it says about an empty list, and about the Esc key.
    pub fn hints(&self, cx: &App) -> [Option<&'static str>; 2] {
        [self.empty_text(cx), self.escape(cx)]
    }
}
