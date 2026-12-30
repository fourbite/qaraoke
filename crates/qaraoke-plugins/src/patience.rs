//! How long a file of a package may take. A small one can be made to be slow in ways that no limit on sizes sees.

use std::time::{Duration, Instant};

/// The font of the app takes a tenth of a second in a debug build, and 32 MB in a zip about as long.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// The moment from which on nobody waits any more.
#[derive(Clone, Copy)]
pub struct End(Instant);

impl End {
    pub fn after(patience: Duration) -> Self {
        Self(Instant::now() + patience)
    }

    pub fn is_over(self) -> bool {
        // untested: no test is there at exactly this moment
        Instant::now() > self.0
    }
}
