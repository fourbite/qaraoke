mod main_window;
mod theme;
mod words;

use gpui::QuitMode;

fn main() {
    gpui_platform::application()
        // One window is the whole app, so closing it ends the app on macOS too.
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            let window = main_window::open(cx);
            // Without its window the app would run on with nothing to see or close.
            cx.spawn(async move |_| window.await.expect("the main window opens"))
                .detach();
            cx.activate(true);
        });
}
