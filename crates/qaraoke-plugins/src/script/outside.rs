//! The other end of a [`Script`] that runs in a program of its own and not in a box. It hears the same from the same waiting
//! list, and asks for the same. Who may be one is not decided here.

use std::sync::Arc;

use serde_json::Value;

use super::{Asks, Script, Shared};
use crate::package::shown;

/// What the connection to such a program has. The app has the [`Script`], and the program is gone when one of the two is.
pub struct Outside {
    shared: Arc<Shared>,
    news: Box<dyn Fn() + Send + Sync>,
}

impl Script {
    /// One that runs somewhere else. It has no picture. `news` is called on another thread: when it asks for something, and when
    /// it is gone.
    pub fn outside(news: impl Fn() + Send + Sync + 'static) -> (Self, Outside) {
        let shared = Arc::new(Shared::default());
        let outside = Outside {
            shared: shared.clone(),
            news: Box::new(news),
        };
        (Self { shared }, outside)
    }

    /// Whether the program went away by itself.
    pub fn is_gone(&self) -> bool {
        self.shared.is_over()
    }
}

impl Outside {
    /// Waits for the next thing to hear, as JSON. `None` when one of the two is gone.
    pub fn next(&self) -> Option<String> {
        let (event, _) = self.shared.next()?;
        Some(event.to_json())
    }

    /// Takes in what the program says, or says what is wrong with it. A program draws nothing and remembers by itself, so that
    /// counts as little as a field that nobody knows. What it says can be on its way while another song begins. So it can add the
    /// `number` of the song that it means.
    pub fn take(&self, text: &str) -> Result<(), String> {
        let answer: Value = serde_json::from_str(text).map_err(|_| "this is not JSON")?;
        if !answer.is_object() {
            return Err("this is not an object".to_owned());
        }
        let mut asks = Asks::read(&answer, &[]).map_err(|text| shown(&text))?;
        asks.remember = None;
        let mut state = self.shared.lock();
        let means_another = answer
            .get("number")
            .is_some_and(|number| number.as_u64() != state.number.map(u64::from));
        // Without a number, it means the last song that it was told of.
        if means_another || state.heard != state.song {
            asks.leave_song_alone();
        }
        let is_news = !asks.is_empty();
        state.asks.add(asks);
        drop(state);
        if is_news {
            (self.news)();
        }
        Ok(())
    }

    /// Does this once when one of the two is gone, on the thread that ends it, or at once when that was before.
    pub fn when_over(&self, act: impl FnOnce() + Send + 'static) {
        let mut state = self.shared.lock();
        if self.shared.is_over() {
            drop(state);
            act();
        } else {
            state.when_over = Some(Box::new(act));
        }
    }

    /// The program is gone.
    pub fn leave(&self) {
        self.shared.leave();
        (self.news)();
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        self.leave();
    }
}
