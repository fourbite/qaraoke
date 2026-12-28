//! Newer versions of the app: when to look for one, and when to install it. Never while the app is open.

#[cfg(target_os = "macos")]
mod bundle;
mod installed;
#[cfg(target_os = "macos")]
mod signature;
mod source;

use std::{fmt, rc::Rc, sync::Arc, time::Duration};

use gpui::{App, AppContext, Context, Task};

use crate::log::Event;
pub use installed::{Found, Installed};
pub use source::Source;

/// The time between two looks for a newer version.
const LOOK: Duration = Duration::from_secs(24 * 60 * 60);

/// Where newer versions come from. The tests have some of their own.
pub trait Updates: Send + Sync {
    /// Whether anything may go over the network. When it is turned off, a [`fetch`](Self::fetch) that goes on stops.
    fn set_on(&self, is_on: bool);
    /// Gets a newer version ready, and gives whether there is one. It can take minutes, so nobody calls it on the
    /// interface thread.
    fn fetch(&self) -> Result<bool, UpdateTrouble>;
    /// Installs what is ready as soon as the app has ended. Does nothing when it is turned off.
    fn install(&self);
}

/// Why this app never looks for a newer version, whatever the setting says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoUpdates {
    /// Nobody installed it. It was just built.
    Built,
    /// Another Qaraoke was open first, and that one looks.
    Second,
    /// Nothing can take its place where it is, and in Applications something could.
    Misplaced,
    /// Nothing can take its place, and no other place is known to be better.
    Fixed,
}

/// Why there is no update. It only goes into the log, and the next look tries again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateTrouble {
    /// There is no network, or the list of versions is not one.
    NoList,
    /// The network went away, or the list has a version that is not there.
    NotLoaded,
    /// It is not the file that the list has.
    Changed,
    /// It is not signed as this app is.
    NotSigned,
    /// The computer did not take it.
    NotKept,
}

impl fmt::Display for UpdateTrouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NoList => "the list of versions cannot be read",
            Self::NotLoaded => "a newer version was not loaded to its end",
            Self::Changed => "a newer version is not the one in the list",
            Self::NotSigned => "a newer version does not have the right signature",
            Self::NotKept => "there is no place for a newer version",
        })
    }
}

pub struct Updater {
    updates: Result<Arc<dyn Updates>, NoUpdates>,
    is_on: bool,
    log: Rc<dyn Fn(Event)>,
    looks: Option<Task<()>>,
}

impl Updater {
    /// It does nothing until it is turned on, because only the library knows whether it may.
    pub fn new(
        updates: Result<Arc<dyn Updates>, NoUpdates>,
        log: Rc<dyn Fn(Event)>,
        cx: &mut Context<Self>,
    ) -> Self {
        if let Ok(updates) = updates.clone() {
            // The window and all that belongs to it may be gone before the app ends.
            App::on_app_quit(cx, move |_| {
                updates.install();
                async {}
            })
            .detach();
        }
        Self {
            updates,
            is_on: false,
            log,
            looks: None,
        }
    }

    /// Whether it is turned on, or why that changes nothing.
    pub fn is_on(&self) -> Result<bool, NoUpdates> {
        self.updates
            .as_ref()
            .map(|_| self.is_on)
            .map_err(|why| *why)
    }

    pub fn set_on(&mut self, is_on: bool, cx: &mut Context<Self>) {
        self.is_on = is_on;
        if let Ok(updates) = &self.updates {
            updates.set_on(is_on);
            self.looks = is_on.then(|| Self::keep_looking(updates.clone(), self.log.clone(), cx));
        }
        cx.notify();
    }

    fn keep_looking(
        updates: Arc<dyn Updates>,
        log: Rc<dyn Fn(Event)>,
        cx: &Context<Self>,
    ) -> Task<()> {
        cx.spawn(async move |_, cx| {
            loop {
                let updates = updates.clone();
                match cx.background_spawn(async move { updates.fetch() }).await {
                    Ok(true) => log(Event::UpdateReady),
                    Ok(false) => {}
                    Err(trouble) => log(Event::NoUpdate(trouble)),
                }
                cx.background_executor().timer(LOOK).await;
            }
        })
    }
}
