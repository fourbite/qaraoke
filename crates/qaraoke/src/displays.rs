//! The displays of the computer, and the one that has the lyrics.

use gpui::{App, Bounds, Context, DisplayId, Entity, Pixels, PlatformDisplay, Subscription};

use crate::{
    host::Host,
    words::{self, Text},
};

/// The start of the name of a setting, before the display it is about, and its two values. Each display has
/// its own, so that one keeps its choice while it is away.
const LYRICS: &str = "lyrics_display:";
const ON: &str = "on";
const OFF: &str = "off";

/// What the system says about a display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    /// The same each time the display is connected.
    pub key: String,
    /// What people know it by, such as "LG TV".
    pub name: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    pub id: DisplayId,
    pub bounds: Bounds<Pixels>,
    about: About,
}

impl Display {
    #[cfg(test)]
    pub fn new(id: DisplayId, bounds: Bounds<Pixels>) -> Self {
        let (key, name) = (String::new(), None);
        let about = About { key, name };
        Self { id, bounds, about }
    }

    pub fn name(&self) -> Text<String> {
        let name = self.about.name.clone();
        name.map_or_else(|| words::OTHER_DISPLAY.into(), Text::from)
    }

    fn setting(&self) -> String {
        format!("{LYRICS}{}", self.about.key)
    }
}

/// Tells its observers when a display comes, goes or changes, and when the lyrics have another place.
pub struct Displays {
    host: Entity<Host>,
    about: fn(&dyn PlatformDisplay) -> About,
    connected: Vec<Display>,
    first_window: Option<DisplayId>,
    _changes: Subscription,
}

impl Displays {
    /// `first_window` is the display that the window with the picker is on.
    pub fn new(
        host: Entity<Host>,
        about: fn(&dyn PlatformDisplay) -> About,
        first_window: Option<DisplayId>,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        let changes = cx.observe_displays(move |_, cx| {
            let _ = this.update(cx, Self::look);
        });
        Self {
            host,
            about,
            connected: connected(about, cx),
            first_window,
            _changes: changes,
        }
    }

    fn look(&mut self, cx: &mut Context<Self>) {
        self.connected = connected(self.about, cx);
        cx.notify();
    }

    pub fn first_window_moved(&mut self, to: Option<DisplayId>, cx: &mut Context<Self>) {
        self.first_window = to;
        self.look(cx);
    }

    /// Where the lyrics could go. Over the picker is no such place.
    fn others(&self) -> impl Iterator<Item = &Display> {
        let others = self.connected.iter();
        others.filter(|display| Some(display.id) != self.first_window)
    }

    pub fn has_others(&self) -> bool {
        self.others().next().is_some()
    }

    /// The one with the lyrics, unless they are in the first window.
    pub fn with_lyrics(&self, cx: &App) -> Option<&Display> {
        let host = self.host.read(cx);
        self.others()
            .find(|display| host.setting(&display.setting()) == Some(ON))
    }

    /// Moves the lyrics by some places: the first window, and then each other display. After the last one
    /// comes the first window again.
    pub fn move_lyrics(&mut self, by: i8, cx: &mut Context<Self>) {
        let with_lyrics = self.with_lyrics(cx).map(|display| display.id);
        let others: Vec<_> = self.others().cloned().collect();
        let place = others.iter().position(|it| Some(it.id) == with_lyrics);
        let place = place.map_or(0, |place| place + 1) as isize;
        let place = (place + isize::from(by)).rem_euclid(others.len() as isize + 1);
        self.host.update(cx, |host, _| {
            for (other, display) in (1..).zip(&others) {
                let value = if other == place { ON } else { OFF };
                host.set_setting(&display.setting(), value);
            }
        });
        cx.notify();
    }
}

fn connected(about: fn(&dyn PlatformDisplay) -> About, cx: &App) -> Vec<Display> {
    let displays = cx.displays().into_iter();
    let displays = displays.map(|display| Display {
        id: display.id(),
        bounds: display.bounds(),
        about: about(display.as_ref()),
    });
    displays.collect()
}
