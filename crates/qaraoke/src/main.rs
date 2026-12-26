mod main_window;
mod theme;
mod words;

use gpui::QuitMode;

fn main() {
    gpui_platform::application()
        // One window is the whole app, so closing it ends the app on macOS too.
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            main_window::open(cx).expect("the main window opens");
            cx.activate(true);
        });
}
