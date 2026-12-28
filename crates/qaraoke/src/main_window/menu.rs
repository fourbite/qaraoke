//! The menu bar of macOS, and the keys that every app has there.

use gpui::{Action, App, Context, Div, KeyBinding, Menu, MenuItem, actions, prelude::*};
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;

use super::{MainWindow, ToggleFullScreen};
use crate::{
    language::Language,
    report::{HELP, KNOWN_PROBLEMS},
    words,
};

actions!(
    qaraoke,
    [
        About,
        Hide,
        HideOthers,
        ShowAll,
        Quit,
        Minimize,
        CloseWindow,
        KnownProblems,
        GetHelp
    ]
);

/// The menu shows a key only when it is bound to the action of the item. An action does not know that
/// its key is held down, so the key leaves the work to `OncePressed`, and only the item does it here.
#[derive(Clone, Debug, Action)]
#[action(namespace = qaraoke, no_json)]
struct ToggleSettings {
    is_from_key: bool,
}

/// GPUI looks for the key of an item with this, and has to find the one above.
impl PartialEq for ToggleSettings {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The same for the report.
#[derive(Clone, Debug, Action)]
#[action(namespace = qaraoke, no_json)]
struct ToggleReport {
    is_from_key: bool,
}

impl PartialEq for ToggleReport {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// The key of the full screen is bound already.
pub(super) fn set(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-,", ToggleSettings { is_from_key: true }, None),
        KeyBinding::new("cmd-r", ToggleReport { is_from_key: true }, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
    ]);
    // These also work while the window is in the Dock.
    cx.on_action(|_: &About, _| show_about());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &ShowAll, cx| cx.unhide_other_apps());
    cx.on_action(|_: &KnownProblems, cx| cx.open_url(KNOWN_PROBLEMS));
    cx.on_action(|_: &GetHelp, cx| cx.open_url(HELP));
    cx.on_action(|_: &Quit, cx| cx.quit());
    show(cx);
    // The menus keep their names until they are made again.
    cx.observe_global::<Language>(show).detach();
}

fn show(cx: &mut App) {
    cx.set_menus([
        Menu::new(words::APP_NAME).items([
            MenuItem::action(words::ABOUT.get(cx), About),
            MenuItem::separator(),
            MenuItem::action(
                words::OPEN_SETTINGS.get(cx),
                ToggleSettings { is_from_key: false },
            ),
            MenuItem::separator(),
            MenuItem::action(words::HIDE.get(cx), Hide),
            MenuItem::action(words::HIDE_OTHERS.get(cx), HideOthers),
            MenuItem::action(words::SHOW_ALL.get(cx), ShowAll),
            MenuItem::separator(),
            MenuItem::action(words::QUIT.get(cx), Quit),
        ]),
        Menu::new(words::VIEW.get(cx)).items([MenuItem::action(
            words::FULL_SCREEN.get(cx),
            ToggleFullScreen,
        )]),
        Menu::new(words::WINDOW.get(cx)).items([
            MenuItem::action(words::MINIMIZE.get(cx), Minimize),
            MenuItem::action(words::CLOSE.get(cx), CloseWindow),
        ]),
        Menu::new(words::HELP.get(cx)).items([
            MenuItem::action(words::KNOWN_PROBLEMS.get(cx), KnownProblems),
            MenuItem::action(
                words::OPEN_REPORT.get(cx),
                ToggleReport { is_from_key: false },
            ),
            MenuItem::action(words::GET_HELP.get(cx), GetHelp),
        ]),
    ]);
}

/// The window of the system, with the name and the version from the bundle.
fn show_about() {
    if let Some(marker) = MainThreadMarker::new() {
        NSApplication::sharedApplication(marker).orderFrontStandardAboutPanel(None);
    }
}

impl MainWindow {
    /// What the menus do with the first window, also from the one with the lyrics.
    pub(super) fn menu_actions(window: Div, cx: &Context<Self>) -> Div {
        window
            .on_action(cx.listener(|this, _: &Minimize, _, cx| {
                this.in_first_window(|window| window.minimize_window(), cx);
            }))
            .on_action(cx.listener(|this, _: &CloseWindow, _, cx| {
                this.in_first_window(|window| window.remove_window(), cx);
            }))
            .on_action(cx.listener(|this, action: &ToggleSettings, _, cx| {
                if action.is_from_key {
                    return cx.propagate();
                }
                this.touched(cx);
                this.toggle_settings(cx);
            }))
            .on_action(cx.listener(|this, action: &ToggleReport, _, cx| {
                if action.is_from_key {
                    return cx.propagate();
                }
                this.touched(cx);
                this.toggle_report(cx);
            }))
    }
}
