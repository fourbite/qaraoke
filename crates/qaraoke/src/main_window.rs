//! The window of the app: its two screens, and what each key does on them.

use std::path::PathBuf;

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, KeyBinding, Render, Result, Subscription, Task,
    TitlebarOptions, Window, WindowAppearance, WindowBounds, WindowHandle, WindowOptions, actions,
    div, prelude::*, px, size,
};

use crate::{
    picker::{Picker, PickerEvent},
    player::{OpenSpeaker, Player, PlayerEvent},
    search_box::{Edited, Move, SearchBox, take_typing},
    stage::Stage,
    theme, words,
};

/// The setting with the path of the SoundFont that worked last.
const SOUND_FONT: &str = "sound_font";

/// Rows for one press of Page Up or Page Down.
const PAGE: isize = 10;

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
        SingNow,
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
        KeyBinding::new("enter", SingNow, on),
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
    ]);
    #[cfg(target_os = "macos")]
    cx.bind_keys([
        KeyBinding::new("cmd-enter", SingNow, on),
        KeyBinding::new("cmd-o", AddFolder, on),
        KeyBinding::new("cmd-a", SelectAll, on),
        KeyBinding::new("cmd-c", Copy, on),
        KeyBinding::new("cmd-x", Cut, on),
        KeyBinding::new("cmd-v", Paste, on),
    ]);
    #[cfg(not(target_os = "macos"))]
    cx.bind_keys([
        KeyBinding::new("ctrl-enter", SingNow, on),
        KeyBinding::new("ctrl-o", AddFolder, on),
        KeyBinding::new("ctrl-a", SelectAll, on),
        KeyBinding::new("ctrl-c", Copy, on),
        KeyBinding::new("ctrl-x", Cut, on),
        KeyBinding::new("ctrl-v", Paste, on),
    ]);
}

pub struct MainWindow {
    focus: FocusHandle,
    search: Entity<SearchBox>,
    picker: Entity<Picker>,
    player: Entity<Player>,
    /// The stage of the song that is on.
    stage: Option<Entity<Stage>>,
    screen: Screen,
    _subscriptions: [Subscription; 3],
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
        let picker =
            cx.new(|cx| Picker::new(start.data_folder, search.clone(), player.clone(), cx));

        let sound_font = start.sound_font;
        let subscriptions = [
            // Someone types on the stage: the song goes on, and the text is in the search already.
            cx.subscribe(&search, |this, _, _: &Edited, cx| {
                this.show(Screen::Picker, cx)
            }),
            cx.subscribe(&player, |this, _, event, cx| this.on_player(event, cx)),
            cx.subscribe(&picker, move |this, _, event, cx| {
                this.on_picker(event, sound_font.clone(), cx);
            }),
        ];
        Self {
            focus,
            search,
            picker,
            player,
            stage: None,
            screen: Screen::Picker,
            _subscriptions: subscriptions,
        }
    }

    fn on_picker(
        &mut self,
        event: &PickerEvent,
        sound_font: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        match event {
            PickerEvent::LibraryOpened => {
                let last = self.picker.read(cx).setting(SOUND_FONT).map(PathBuf::from);
                if let Some(path) = sound_font.or(last) {
                    let player = &self.player;
                    player.update(cx, |player, cx| player.use_sound_font(path, cx));
                }
            }
            PickerEvent::Sing { path, encoding } => {
                let encoding = encoding.clone();
                let player = &self.player;
                player.update(cx, |player, cx| player.sing(path, encoding, cx));
            }
        }
    }

    fn on_player(&mut self, event: &PlayerEvent, cx: &mut Context<Self>) {
        match event {
            PlayerEvent::SoundFontOpened(path) => {
                // A path that is not text cannot be kept, and has to be given again next time.
                if let Some(path) = path.to_str() {
                    let picker = &self.picker;
                    picker.update(cx, |picker, _| picker.set_setting(SOUND_FONT, path));
                }
            }
            PlayerEvent::Started => self.open_stage(cx),
            PlayerEvent::Ended => self.close_stage(cx),
            PlayerEvent::Failed(trouble) => {
                if self.player.read(cx).song().is_none() {
                    self.close_stage(cx);
                }
                let text = words::trouble(*trouble);
                let picker = &self.picker;
                picker.update(cx, |picker, cx| picker.say_trouble(text, cx));
            }
        }
    }

    fn open_stage(&mut self, cx: &mut Context<Self>) {
        let Some(song) = self.player.read(cx).song().cloned() else {
            return;
        };
        let player = self.player.clone();
        let place = move |cx: &mut App| player.update(cx, |player, _| player.place());
        self.stage = Some(cx.new(|_| Stage::new(song.title, song.artist, song.lyrics, place)));
        // What is typed next is a new search.
        self.search.update(cx, |search, cx| search.select_all(cx));
        self.show(Screen::Stage, cx);
    }

    fn close_stage(&mut self, cx: &mut Context<Self>) {
        self.stage = None;
        self.show(Screen::Picker, cx);
    }

    fn show(&mut self, screen: Screen, cx: &mut Context<Self>) {
        self.screen = screen;
        cx.notify();
    }

    fn leave_picker(&mut self, cx: &mut Context<Self>) {
        if !self.search.read(cx).text().is_empty() {
            self.search.update(cx, SearchBox::clear);
        } else if self.stage.is_some() {
            self.show(Screen::Stage, cx);
        }
    }

    fn picker_keys(&self, screen: gpui::Div, cx: &Context<Self>) -> gpui::Div {
        let moves = |by| {
            move |this: &mut Self, cx: &mut Context<Self>| {
                this.picker
                    .update(cx, |picker, cx| picker.move_selection(by, cx));
            }
        };
        let screen = on::<SelectPrevious>(screen, cx, moves(-1));
        let screen = on::<SelectNext>(screen, cx, moves(1));
        let screen = on::<SelectPageUp>(screen, cx, moves(-PAGE));
        let screen = on::<SelectPageDown>(screen, cx, moves(PAGE));
        screen
            .on_action(cx.listener(|this, _: &SingNow, _, cx| {
                this.picker.update(cx, Picker::sing_selected);
            }))
            .on_action(cx.listener(|this, _: &AddFolder, _, cx| {
                this.picker.update(cx, Picker::ask_for_folder);
            }))
            .on_action(cx.listener(|this, _: &LeavePicker, _, cx| this.leave_picker(cx)))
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
        let screen = div().size_full().relative().track_focus(&self.focus);
        match (self.screen, &self.stage) {
            (Screen::Stage, Some(stage)) => self
                .stage_keys(screen.key_context(STAGE), cx)
                .child(stage.clone())
                .child(take_typing(&self.search)),
            _ => {
                let screen = self.picker_keys(screen.key_context(PICKER), cx);
                self.text_keys(screen, cx).child(self.picker.clone())
            }
        }
    }
}

#[cfg(test)]
mod tests;
