//! The window for the lyrics on another display, while the first window keeps the picker.

use gpui::{
    AnyView, AnyWindowHandle, App, Context, Entity, Render, Subscription, Task, WeakEntity, Window,
    WindowBounds, WindowOptions, div, prelude::*,
};

use super::{Keys, MainWindow, Screen};
use crate::{displays::Display, idle::Idle, search_box::take_typing, words};

/// The window on another display, from the moment that it is wanted.
pub(super) struct StageWindow {
    display: Display,
    /// There is none until it is open.
    window: Option<AnyWindowHandle>,
    _opening: Task<()>,
}

impl StageWindow {
    /// A key in this window can be what closes it, and then it is still busy.
    fn close(self, cx: &mut App) {
        if let Some(window) = self.window {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, window, _| window.remove_window());
            });
        }
    }
}

/// The lyrics, the break or the clock, and the countdown on top. What it shows and what its keys do is up to
/// the first window.
struct LyricsScreen {
    first: WeakEntity<MainWindow>,
    _subscriptions: [Subscription; 2],
}

impl Render for LyricsScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let first = self.first.upgrade();
        div().size_full().children(first.map(|first| {
            first.update(cx, |first, cx| {
                let screen = first
                    .with_keys(first.keys(), cx)
                    .children(first.lyrics_view())
                    .children(
                        first
                            .takes_typing(cx)
                            .then(|| take_typing(&first.typed_text(cx))),
                    );
                first.with_window_keys(screen, window, cx)
            })
        }))
    }
}

impl MainWindow {
    /// Whether the lyrics have a window of their own.
    pub(super) fn are_lyrics_away(&self) -> bool {
        let window = self.stage_window.as_ref();
        window.is_some_and(|it| it.window.is_some())
    }

    /// What is on the other display.
    fn lyrics_view(&self) -> Option<AnyView> {
        let summary = || self.summary.clone().map(AnyView::from);
        let invitation = || self.invitation.clone().map(AnyView::from);
        self.break_or_stage().or_else(summary).or_else(invitation)
    }

    /// What people sing from, or wait with.
    pub(super) fn break_or_stage(&self) -> Option<AnyView> {
        let score = self.score_page.as_ref().map(|(page, _)| page.clone());
        let between_songs = self.between_songs.clone().map(AnyView::from);
        let first = score.map(AnyView::from).or(between_songs);
        first.or_else(|| self.stage.clone().map(AnyView::from))
    }

    /// Opens, moves or closes the window of the lyrics, when it is not where it has to be.
    pub(super) fn place_lyrics(&mut self, cx: &mut Context<Self>) {
        let wanted = self.displays.read(cx).with_lyrics(cx).cloned();
        if self.stage_window.as_ref().map(|it| &it.display) == wanted.as_ref() {
            return;
        }
        if let Some(window) = self.stage_window.take() {
            window.close(cx);
            // Whoever sings needs the words, also when the television went by itself.
            if wanted.is_none() && self.break_or_stage().is_some() {
                self.show(Screen::Stage, cx);
            }
        }
        self.stage_window = wanted.map(|display| StageWindow {
            _opening: Self::open_stage_window(&display, self.first_window, cx),
            display,
            window: None,
        });
        cx.notify();
    }

    fn open_stage_window(
        display: &Display,
        first_window: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let options = options(display);
        // Somebody may be in another app when the display comes back.
        let is_in_front = cx.active_window().is_some();
        cx.spawn(async move |this, cx| {
            let first = this.clone();
            let opening = cx.update(|cx| {
                cx.open_window(options, move |window, cx| lyrics_screen(first, window, cx))
            });
            if opening.await.is_err() {
                // The lyrics stay in the first window until a display changes.
                let _ = this.update(cx, |this, _| this.stage_window = None);
            } else if is_in_front {
                // On macOS the new window has the keys now, but the picker is in the first one.
                let _ = first_window.update(cx, |_, window, _| window.activate_window());
            }
        })
    }

    /// Runs when anything here has changed.
    pub(super) fn follow_itself(&mut self, cx: &mut Context<Self>) {
        let is_away = self.are_lyrics_away();
        let has_keys = !(is_away && matches!(self.keys(), Keys::Stage | Keys::Break | Keys::Score));
        self.picker
            .update(cx, |picker, cx| picker.set_has_keys(has_keys, cx));
        if !is_away || self.stage.is_some() || self.between_songs.is_some() {
            self.invitation = None;
        } else if self.invitation.is_none() {
            let idle = self.idle.clone();
            self.invitation = Some(idle.unwrap_or_else(|| self.new_idle(cx)));
        }
    }

    pub(super) fn new_idle(&mut self, cx: &mut Context<Self>) -> Entity<Idle> {
        self.follow_motion(cx);
        let clock = self.system.clock.clone();
        let lets_guess = self.host.read(cx).lets_guess();
        let phones = self.phones.clone();
        cx.new(|cx| Idle::new(clock, lets_guess, cx).with_phones(phones))
    }

    /// Does something with the first window. It may be the one whose key asks for that, and is busy then.
    pub(super) fn in_first_window(
        &self,
        act: impl FnOnce(&mut Window) + 'static,
        cx: &mut Context<Self>,
    ) {
        let window = self.first_window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, _| act(window));
        });
    }
}

/// A window without a frame that covers the display.
fn options(display: &Display) -> WindowOptions {
    // The full screen of macOS is a space of its own. With one space for all displays, the first window
    // would be gone behind it.
    let bounds = if cfg!(target_os = "macos") {
        WindowBounds::Windowed(display.bounds)
    } else {
        WindowBounds::Fullscreen(display.bounds)
    };
    WindowOptions {
        window_bounds: Some(bounds),
        display_id: Some(display.id),
        titlebar: None,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        app_id: Some(super::APP_ID.to_owned()),
        // The keys are mostly in the first window, and GPUI would draw this one 30 times a second then.
        inactive_frame_interval: None,
        ..Default::default()
    }
}

fn lyrics_screen(
    first: WeakEntity<MainWindow>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<LyricsScreen> {
    window.set_window_title(words::APP_NAME);
    #[cfg(target_os = "macos")]
    window.toggle_simple_fullscreen();
    let main = first.upgrade().expect("it owns the task that opens this");
    main.update(cx, |main, cx| {
        window.focus(&main.focus, cx);
        if let Some(stage_window) = &mut main.stage_window {
            stage_window.window = Some(window.window_handle());
        }
        // The first window shows the picker from now on.
        main.show(Screen::Picker, cx);
        // This window is drawn before anybody hears of the change.
        main.follow_itself(cx);
    });
    let closes = first.clone();
    window.on_window_should_close(cx, move |_, cx| {
        // The two are one app. The first window takes this one along.
        let close = |main: &mut MainWindow, cx: &mut Context<MainWindow>| {
            main.in_first_window(Window::remove_window, cx);
        };
        closes.update(cx, close).is_err()
    });
    cx.new(|cx| LyricsScreen {
        _subscriptions: [
            cx.observe(&main, |_, _, cx| cx.notify()),
            // It has the same keys as the first one.
            cx.observe_window_activation(window, |this: &mut LyricsScreen, window, cx| {
                if !window.is_window_active() {
                    let _ = this.first.update(cx, MainWindow::pause_taps);
                }
            }),
        ],
        first,
    })
}

/// Closes the window of the lyrics together with the first one.
pub(super) fn end(main: &mut MainWindow, cx: &mut App) {
    if let Some(window) = main.stage_window.take() {
        window.close(cx);
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Bounds, DisplayId, point, px, size};

    use super::*;

    #[test]
    fn the_window_covers_its_display_and_has_no_frame() {
        let id = DisplayId::new(7);
        let bounds = Bounds::new(point(px(1920.), px(0.)), size(px(3840.), px(2160.)));
        let options = options(&Display::new(id, bounds));
        assert_eq!(options.display_id, Some(id));
        assert_eq!(options.window_bounds.unwrap().get_bounds(), bounds);
        assert!(options.titlebar.is_none());
        assert!(!options.is_movable && !options.is_resizable && !options.is_minimizable);
        assert!(!options.focus);
        assert_eq!(options.app_id.as_deref(), Some("dev.fourbite.qaraoke"));
        assert_eq!(options.inactive_frame_interval, None);
    }
}
