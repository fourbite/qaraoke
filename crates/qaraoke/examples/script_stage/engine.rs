//! What both ways to run a script have in common. A way is a [`Engine`]: it runs JavaScript, and nothing in it knows
//! what a picture is.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use serde_json::Value;

/// Gives the time. A test brings its own, which goes on each time that somebody looks.
pub type Clock = Arc<dyn Fn() -> Instant + Send + Sync>;

/// How long a script may think about one answer.
pub const ANSWER: Duration = Duration::from_millis(50);

/// How long it may take to load, and also to give its first picture. Nothing waits for either.
pub const LOAD: Duration = Duration::from_millis(500);

/// What a script that is late still gets, to end what it does by itself. After that it is taken for stuck. The engine only
/// looks now and then whether it should end, and in the closed box that can take a tenth of a second.
pub const GRACE: Duration = Duration::from_millis(450);

/// For the objects of a script. `glue.c` has the same numbers for the closed box.
pub const MEMORY: usize = 32 * 1024 * 1024;
pub const STACK: usize = 256 * 1024;

/// The longest answer in bytes.
pub const LONGEST: usize = 256 * 1024;

/// Runs in front of each script. QuickJS takes the start of `Math.random` from the system, and there is no way to give it
/// another one from outside. It has no `Date` and no `performance` here. `Atomics` can wait for a time, and only the
/// engine in the app has it.
pub const FIRST: &str = "
{
    delete globalThis.Atomics;
    delete globalThis.SharedArrayBuffer;
    let seed = 181;
    Math.random = () => {
        seed = (seed + 0x6D2B79F5) | 0;
        let mixed = Math.imul(seed ^ (seed >>> 15), seed | 1);
        mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
        return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
    };
}";

/// Why there is no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// It took too long, and ended when it was told to.
    Late,
    /// It took too long, and does not end.
    Stuck,
    TooMuchMemory,
    /// What the script threw, as a text.
    Threw(String),
    /// What it answered is not a picture. The text says what is wrong.
    Rubbish(String),
    /// The engine itself cannot go on.
    Broken,
}

impl Failure {
    /// The script cannot be asked again after this.
    pub fn is_final(&self) -> bool {
        matches!(self, Self::Stuck | Self::Broken)
    }

    /// Out of memory is a thing that a script can throw, and also catch. When it catches it, it goes on with what it has.
    pub fn thrown(text: &str) -> Self {
        if text.contains("out of memory") {
            Self::TooMuchMemory
        } else {
            Self::Threw(text.chars().take(200).collect())
        }
    }
}

pub trait Engine {
    fn load(&mut self, script: &str) -> Result<(), Failure>;

    /// Calls `hear` of the script with an event in JSON, and gives it this long. It gives something back, or nothing.
    fn hear(&mut self, event: &str, time: Duration) -> Result<Option<Value>, Failure>;
}

/// The two ways.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Box,
    App,
}

impl Way {
    pub const ALL: [Self; 2] = [Self::Box, Self::App];

    pub fn open(self, clock: Clock) -> Result<Box<dyn Engine>, Failure> {
        // The size of the app with only one of them is measured with these.
        const HAS_BOX: bool = option_env!("WITHOUT_BOX").is_none();
        const HAS_APP: bool = option_env!("WITHOUT_APP").is_none();
        match self {
            Self::Box if HAS_BOX => Ok(Box::new(super::in_box::InBox::new(clock)?)),
            Self::App if HAS_APP => Ok(Box::new(super::in_app::InApp::new(clock)?)),
            _ => Err(Failure::Broken),
        }
    }
}
