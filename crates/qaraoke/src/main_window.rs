//! The window of the app: its two screens, and what each key does on them.

use std::path::{Path, PathBuf};

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, KeyBinding, KeyDownEvent, Render, Result,
    Subscription, Task, TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowHandle,
    WindowOptions, actions, div, prelude::*, px, size,
};

use crate::{
    host::{Host, HostEvent},
    picker::{Picker, SongChosen},
    player::{OpenSpeaker, Place, Player, PlayerEvent},
    search_box::{Edited, Move, SearchBox, take_typing},
    stage::Stage,
    theme, words,
};

/// The setting with the path of the SoundFont that worked last.
const SOUND_FONT: &str = "sound_font";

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

/// On Windows, Ctrl cannot take the place of both keys.
const FULL_SCREEN: &str = if cfg!(target_os = "macos") {
    "cmd-ctrl-f"
} else {
    "f11"
};

/// The key contexts of the two screens.
const PICKER: &str = "Picker";
const STAGE: &str = "Stage";

actions!(
    qaraoke,
    [
        SelectPrevious,
        SelectNext,
        SelectPageUp,
        SelectPageDown,
        SwitchList,
        Choose,
        SingNow,
        MoveUp,
        MoveDown,
        ToggleSkipped,
        ToggleFullScreen,
        AddFolder,
        LeavePicker,
        LeaveStage,
        TogglePause,
        Play,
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
    cx.bind_keys([
        KeyBinding::new("up", SelectPrevious, on),
        KeyBinding::new("down", SelectNext, on),
        KeyBinding::new("pageup", SelectPageUp, on),
        KeyBinding::new("pagedown", SelectPageDown, on),
        KeyBinding::new("tab", SwitchList, on),
        KeyBinding::new("enter", Choose, on),
        KeyBinding::new("escape", LeavePicker, on),
        KeyBinding::new("left", CursorLeft, on),
        KeyBinding::new("right", CursorRight, on),
        KeyBinding::new("home", CursorStart, on),
        KeyBinding::new("end", CursorEnd, on),
        KeyBinding::new("shift-left", SelectLeft, on),
        KeyBinding::new("shift-right", SelectRight, on),
        KeyBinding::new("shift-home", SelectStart, on),
        KeyBinding::new("shift-end", SelectEnd, on),
        KeyBinding::new("backspace", DeleteBack, on),
        KeyBinding::new("shift-backspace", DeleteBack, on),
        KeyBinding::new("delete", DeleteForward, on),
        KeyBinding::new("escape", LeaveStage, Some(STAGE)),
        KeyBinding::new("space", TogglePause, Some(STAGE)),
        KeyBinding::new("enter", Play, Some(STAGE)),
        KeyBinding::new(FULL_SCREEN, ToggleFullScreen, None),
        KeyBinding::new(command!("enter"), SingNow, on),
        KeyBinding::new(command!("up"), MoveUp, on),
        KeyBinding::new(command!("down"), MoveDown, on),
        KeyBinding::new(command!("e"), ToggleSkipped, on),
        KeyBinding::new(command!("o"), AddFolder, on),
        KeyBinding::new(command!("a"), SelectAll, on),
        KeyBinding::new(command!("c"), Copy, on),
        KeyBinding::new(command!("x"), Cut, on),
        KeyBinding::new(command!("v"), Paste, on),
    ]);
}

/// A key that takes a song out of the queue. An action does not know that its key is held down, and
/// then a queue would be empty in a second. So these two are no actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OncePressed {
    Skip,
    Remove,
}

impl OncePressed {
    fn new(event: &KeyDownEvent, cx: &App) -> Option<Self> {
        let modifiers = event.keystroke.modifiers;
        if !modifiers.secondary(cx) || modifiers.number_of_modifiers() != 1 {
            return None;
        }
        match event.keystroke.key.as_str() {
            "right" => Some(Self::Skip),
            "backspace" => Some(Self::Remove),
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
    /// The stage of the song that is on, or of the next one while it opens.
    stage: Option<Entity<Stage>>,
    screen: Screen,
    /// Somebody chose a song and did not type since, so its stage opens when it starts.
    awaits_stage: bool,
    _subscriptions: [Subscription; 4],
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
    pub open_speaker: OpenSpeaker,
}

impl MainWindow {
    pub fn new(start: Start, window: &mut Window, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let search = cx.new(|_| SearchBox::new(focus.clone()));
        let player = cx.new(|_| Player::new(start.open_speaker));
        let host = cx.new(|cx| Host::new(start.data_folder, player.clone(), cx));
        let picker = cx.new(|cx| Picker::new(host.clone(), search.clone(), player.clone(), cx));

        let sound_font = start.sound_font;
        let subscriptions = [
            // Someone types on the stage: the song goes on, and the text is in the search already.
            cx.subscribe(&search, |this, _, _: &Edited, cx| {
                this.awaits_stage = false;
                this.show(Screen::Picker, cx);
            }),
            cx.subscribe(&player, |this, _, event, cx| {
                if let PlayerEvent::SoundFontOpened(path) = event {
                    this.keep_sound_font(path, cx);
                }
            }),
            cx.subscribe(&host, move |this, _, event, cx| {
                this.on_host(event, sound_font.as_ref(), cx);
            }),
            cx.subscribe(&picker, |this, _, _: &SongChosen, _| {
                this.awaits_stage = true
            }),
        ];
        Self {
            focus,
            search,
            host,
            picker,
            player,
            stage: None,
            screen: Screen::Picker,
            awaits_stage: false,
            _subscriptions: subscriptions,
        }
    }

    /// A path that is not text cannot be kept, and has to be given again next time.
    fn keep_sound_font(&self, path: &Path, cx: &mut Context<Self>) {
        if let Some(path) = path.to_str() {
            self.host
                .update(cx, |host, _| host.set_setting(SOUND_FONT, path));
        }
    }

    fn on_host(&mut self, event: &HostEvent, sound_font: Option<&PathBuf>, cx: &mut Context<Self>) {
        match event {
            HostEvent::LibraryOpened => {
                let last = self.host.read(cx).setting(SOUND_FONT).map(PathBuf::from);
                if let Some(path) = sound_font.cloned().or(last) {
                    let player = &self.player;
                    player.update(cx, |player, cx| player.use_sound_font(path, cx));
                }
            }
            HostEvent::Started => self.open_stage(cx),
            HostEvent::Ended => {
                self.host.update(cx, Host::sing_next);
                self.leave_stage(cx);
            }
            HostEvent::Failed { .. } => {
                if self.player.read(cx).song().is_none() {
                    self.leave_stage(cx);
                }
            }
            HostEvent::SongsChanged | HostEvent::News(_) => {}
        }
        self.awaits_stage &= self.host.read(cx).opening_title().is_some();
    }

    /// Somebody who looks for a song keeps the picker when the next one starts.
    fn open_stage(&mut self, cx: &mut Context<Self>) {
        let Some(song) = self.player.read(cx).song().cloned() else {
            return;
        };
        let player = self.player.clone();
        let place = move |cx: &mut App| player.update(cx, |player, _| player.place());
        self.stage = Some(cx.new(|_| Stage::new(song.title, song.artist, song.lyrics, place)));
        if std::mem::take(&mut self.awaits_stage) {
            // What is typed next is a new search.
            self.search.update(cx, SearchBox::select_all);
            self.show(Screen::Stage, cx);
        }
        cx.notify();
    }

    /// The song is over. The stage waits for the next one when that is on its way, and has only its
    /// title until then.
    fn leave_stage(&mut self, cx: &mut Context<Self>) {
        let next = self.host.read(cx).opening_title();
        self.stage = next.map(|title| {
            let title = words::opening(&title);
            cx.new(|_| Stage::new(title, None, Vec::new(), |_| Place::default()))
        });
        if self.stage.is_none() {
            self.screen = Screen::Picker;
        }
        cx.notify();
    }

    fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        cx.notify();
    }

    fn leave_picker(&mut self, cx: &mut Context<Self>) {
        let went_back = self.picker.update(cx, Picker::go_back);
        if !went_back && self.player.read(cx).song().is_some() {
            self.show(Screen::Stage, cx);
        }
    }

    fn skip(&mut self, cx: &mut Context<Self>) {
        self.host.update(cx, Host::skip);
        self.awaits_stage = self.host.read(cx).opening_title().is_some();
    }

    /// Keys that do nothing while they are held down.
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(key) = OncePressed::new(event, cx) else {
            return;
        };
        cx.stop_propagation();
        match key {
            _ if event.is_held => {}
            OncePressed::Skip => self.skip(cx),
            OncePressed::Remove if self.screen == Screen::Picker => {
                self.picker.update(cx, Picker::remove_from_queue);
            }
            OncePressed::Remove => {}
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
        let screen = on::<Choose>(screen, cx, acts(Picker::choose));
        let screen = on::<SingNow>(screen, cx, acts(Picker::sing_selected));
        let screen = on::<MoveUp>(screen, cx, acts(|picker, cx| picker.move_in_queue(-1, cx)));
        let screen = on::<MoveDown>(screen, cx, acts(|picker, cx| picker.move_in_queue(1, cx)));
        let screen = on::<ToggleSkipped>(screen, cx, acts(Picker::toggle_skipped));
        on::<AddFolder>(screen, cx, acts(Picker::ask_for_folder))
    }

    fn text_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        fn edits(
            edit: impl Fn(&mut SearchBox, &mut Context<SearchBox>) + 'static,
        ) -> impl Fn(&mut MainWindow, &mut Context<MainWindow>) + 'static {
            move |this, cx| this.search.update(cx, &edit)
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

    fn stage_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        screen
            .on_action(cx.listener(|this, _: &LeaveStage, _, cx| this.show(Screen::Picker, cx)))
            .on_action(cx.listener(|this, _: &TogglePause, _, cx| {
                this.player.update(cx, Player::toggle_pause);
            }))
            .on_action(cx.listener(|this, _: &Play, _, cx| {
                this.player.update(cx, Player::play);
            }))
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

/// Opens the app's window with `root` in it.
pub fn open<V: Render>(
    cx: &mut App,
    root: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> Task<Result<WindowHandle<V>>> {
    theme::load_font(cx);
    // The title bar follows the system otherwise, and is white above a dark screen.
    cx.set_window_appearance(Some(WindowAppearance::Dark));

    let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_min_size: Some(size(px(960.), px(600.))),
        titlebar: Some(TitlebarOptions {
            title: Some(words::APP_NAME.into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    cx.open_window(options, root)
}

impl Render for MainWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let screen = div().size_full();
        let screen = match (self.screen, &self.stage) {
            (Screen::Stage, Some(stage)) => self
                .stage_keys(screen.key_context(STAGE), cx)
                .child(stage.clone())
                .child(take_typing(&self.search)),
            _ => {
                let screen = self.picker_keys(screen.key_context(PICKER), cx);
                self.text_keys(screen, cx).child(self.picker.clone())
            }
        };
        // What goes on top of every screen is another child of this one.
        div()
            .size_full()
            .relative()
            .on_action(|_: &ToggleFullScreen, window, _| window.toggle_fullscreen())
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
            .child(screen.track_focus(&self.focus))
    }
}

#[cfg(test)]
mod tests;
