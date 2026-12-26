use gpui::{AppContext, QuitMode};
use qaraoke::main_window::{self, MainWindow};

fn main() {
    gpui_platform::application()
        // One window is the whole app, so closing it ends the app on macOS too.
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx| {
            let window = main_window::open(cx, |_, cx| cx.new(|_| MainWindow));
            // Without its window the app would run on with nothing to see or close.
            cx.spawn(async move |_| window.await.expect("the main window opens"))
                .detach();
            cx.activate(true);
        });
}
