//! Which presses are only the repeats of a key that is held down.

use gpui::{App, KeyDownEvent, Keystroke};

/// The key that is down. On X11 GPUI does not mark repeats, but it leaves out the release before each, so there a
/// repeat is a press of a key that was not let go.
pub(super) struct HeldKey {
    /// Then only the mark counts: on a Mac the release of a key does not arrive while Cmd is down.
    pub(super) are_repeats_marked: bool,
    /// Only the key that was pressed last repeats.
    last: Option<String>,
    was_down: bool,
}

impl HeldKey {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            are_repeats_marked: cx.compositor_name() != "X11",
            last: None,
            was_down: false,
        }
    }

    /// Has to hear of each press before anything acts on it, also of one that is an action: the screen can change
    /// while its key is down.
    pub(super) fn press(&mut self, key: &Keystroke) {
        // GPUI makes a press of Shift alone when it is let go, and another key can be down all the time.
        if !key.is_modifier_key() {
            self.was_down = self.last.replace(key.key.clone()).as_ref() == Some(&key.key);
        }
    }

    pub(super) fn let_go(&mut self, key: &Keystroke) {
        self.last.take_if(|last| *last == key.key);
    }

    /// Nobody hears that a key is let go while another app has the keyboard.
    pub(super) fn forget(&mut self) {
        self.last = None;
    }

    /// Whether the press that arrives now is a repeat.
    pub(super) fn is_repeat(&self, event: &KeyDownEvent) -> bool {
        event.is_held || (!self.are_repeats_marked && self.was_down)
    }
}
