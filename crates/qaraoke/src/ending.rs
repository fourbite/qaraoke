//! What has to be done before the app ends.

use std::{future::Future, time::Duration};

use async_channel::{Receiver, Sender};
use gpui::{App, Subscription};

/// How long the app waits for one thing when it ends. The updater waits up to a minute for the app, so this has
/// to be much shorter.
const PATIENCE: Duration = Duration::from_secs(10);

/// Holds up the end of the app until this work is done. The work must not need the thread of the interface, which
/// waits here. GPUI itself gives a future only 200 ms then, which can be too short to make a picture.
pub fn wait_for(work: impl Future<Output = ()> + 'static, cx: &App) -> Subscription {
    let mut work = Box::pin(work);
    // The app ends only once, so finished work is never asked again.
    cx.on_app_quit(move |cx| {
        let _ = cx
            .foreground_executor()
            .block_with_timeout(PATIENCE, work.as_mut());
        async {}
    })
}

/// Holds up the end of the app until nobody has a sender of this channel any more.
pub fn wait_until_closed(channel: Receiver<()>, cx: &App) -> Subscription {
    let wait = async move {
        let _ = channel.recv().await;
    };
    wait_for(wait, cx)
}

/// Work in the background that begins now, and that the end of the app waits for until this is dropped, also by a
/// panic. The page and the window that asked for it may be gone by then.
pub fn begin(cx: &App) -> Sender<()> {
    let (working, is_done) = async_channel::bounded::<()>(1);
    let wait = wait_until_closed(is_done.clone(), cx);
    cx.spawn(async move |_| {
        let _ = is_done.recv().await;
        drop(wait);
    })
    .detach();
    working
}
