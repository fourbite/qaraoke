//! QuickJS as WebAssembly in the closed box, where it runs one script. `engine/build.sh` makes the file. Decision 23 in
//! docs/decisions.md says why it runs there.

use std::{
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use serde_json::Value;
use wasmi::{
    CompilationMode, Config, Engine, Error, Instance, Linker, Memory, Module, Store,
    TypedResumableCall, WasmParams, WasmResults,
};

use super::{
    Miss, lines, values,
    work_time::{Clock, ROUGHLY},
};

const QUICKJS: &[u8] = include_bytes!("engine/quickjs.wasm");

/// The steps between two looks at the clocks. They say little about the time of a script. In an empty loop of JavaScript they
/// take some microseconds, and in a loop inside of the engine some milliseconds.
const PORTION: u64 = 2_000_000;

/// How long somebody waits for the end of an answer, on the wall.
pub const PATIENCE: Duration = Duration::from_secs(2);

/// What a thread has to have worked in that time as well, on top of what an answer may take. The engine only looks now and
/// then whether it should end, and that can take a tenth of a second. On a busy computer a thread may not work at all.
const GRACE: Duration = Duration::from_millis(250);

/// Runs in front of each script. QuickJS takes the start of `Math.random` from the clock, so each computer would draw
/// something else.
const FIRST: &str = "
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

/// How the engine says that its memory is full.
pub const NO_MEMORY: &str = "out of memory";
/// A little less than a script may have.
const FULL: usize = 30 * 1024 * 1024;

/// How many bytes of an answer `glue.c` takes.
pub const LONGEST_ANSWER: usize = 256 * 1024;
/// What the whole box can take, as `build.sh` says.
pub const MOST_MEMORY: usize = 48 * 1024 * 1024;

/// The first byte of an answer, as in `glue.c`.
const PICTURE: u8 = 1;
const THROWN: u8 = 2;

/// Until when a script may work on something.
pub struct Allowance {
    start: Instant,
    worked: Duration,
    time: Duration,
}

impl Allowance {
    pub fn new(clock: &Clock, time: Duration) -> Self {
        Self {
            start: (clock.wall)(),
            worked: (clock.worked)(),
            time: time + ROUGHLY,
        }
    }

    pub fn worked(&self, clock: &Clock) -> Duration {
        (clock.worked)().saturating_sub(self.worked)
    }

    fn is_over(&self, clock: &Clock) -> bool {
        self.worked(clock) >= self.time
    }

    fn is_hopeless(&self, clock: &Clock) -> bool {
        self.worked(clock) >= self.time + GRACE
            && (clock.wall)().saturating_duration_since(self.start) >= PATIENCE
    }
}

pub struct ScriptBox<'a> {
    store: Store<()>,
    instance: Instance,
    memory: Memory,
    clock: &'a Clock,
    /// Nobody needs the script any more.
    is_over: &'a AtomicBool,
    /// Where the engine looks whether it should end.
    late: u32,
    /// Where the last answer threw something.
    line: Option<u32>,
    size_of_answer: usize,
}

impl<'a> ScriptBox<'a> {
    pub fn new(
        clock: &'a Clock,
        is_over: &'a AtomicBool,
        allowed: &Allowance,
    ) -> Result<Self, Miss> {
        let module = module();
        let mut store = Store::new(module.engine(), ());
        // Nothing is given to it here, and it asks for nothing.
        let linker = Linker::new(module.engine());
        let instance = linker.instantiate_and_start(&mut store, module);
        let instance = instance.map_err(broken)?;
        let memory = instance.get_memory(&store, "memory").ok_or(Miss::Broken)?;
        let mut this = Self {
            store,
            instance,
            memory,
            clock,
            is_over,
            late: 0,
            line: None,
            size_of_answer: 0,
        };
        this.call::<_, ()>("_initialize", (), allowed)?;
        this.late = this.call("late", (), allowed)?;
        if this.call::<_, i32>("open", (), allowed)? == 0 {
            // untested: the engine always has the memory to open itself
            return Err(Miss::Broken);
        }
        this.ask("run", FIRST, allowed)?;
        Ok(this)
    }

    /// Runs the script, so that its function is there.
    pub fn load(&mut self, script: &str, allowed: &Allowance) -> Result<(), Miss> {
        self.ask("run", script, allowed).map(|_| ())
    }

    /// Calls the function of the script with an event in JSON. It gives something back, or nothing.
    pub fn hear(&mut self, event: &str, allowed: &Allowance) -> Result<Option<Value>, Miss> {
        self.ask("hear", event, allowed)
    }

    /// How much memory it has ever needed. WebAssembly gives none back.
    pub fn memory(&self) -> usize {
        self.memory.data_size(&self.store)
    }

    /// The line in the script at which it threw something the last time it was asked.
    pub fn line(&self) -> Option<u32> {
        self.line
    }

    /// How many bytes the last answer had.
    pub fn size_of_answer(&self) -> usize {
        self.size_of_answer
    }

    /// Hands a text over and gives back what comes out.
    fn ask(&mut self, name: &str, text: &str, allowed: &Allowance) -> Result<Option<Value>, Miss> {
        (self.line, self.size_of_answer) = (None, 0);
        // The engine wants a zero behind the text, and its length without that.
        let bytes = [text.as_bytes(), &[0]].concat();
        let place: u32 = self.call("space", bytes.len() as u32, allowed)?;
        self.write(place, &bytes)?;
        let answer: u64 = self.call(name, (place, text.len() as u32), allowed)?;
        let is_late = allowed.is_over(self.clock);
        self.write(self.late, &[0; 4])?;

        self.read_answer(answer, is_late)
    }

    /// The upper half of the number is the place of the answer, the lower half its length.
    fn read_answer(&mut self, answer: u64, is_late: bool) -> Result<Option<Value>, Miss> {
        let (place, length) = ((answer >> 32) as usize, answer as u32 as usize);
        let memory = self.memory.data(&self.store);
        let answer = memory.get(place..).and_then(|rest| rest.get(..length));
        let (kind, answer) = answer.and_then(<[u8]>::split_first).ok_or(Miss::Broken)?;
        self.size_of_answer = answer.len();
        match *kind {
            THROWN => {
                let text = String::from_utf8_lossy(answer);
                // After a zero, it says where it was.
                let (text, stack) = text.split_once('\0').unwrap_or((&text, ""));
                self.line = lines::line_in(stack);
                // Without memory for an error, the engine throws nothing.
                let is_full = text == "null" && self.memory() >= FULL;
                Err(Miss::thrown(
                    if is_full { NO_MEMORY } else { text },
                    is_late,
                ))
            }
            _ if is_late => Err(Miss::Late),
            PICTURE => values::read(answer).map(Some).ok_or(Miss::Broken),
            _ => Ok(None),
        }
    }

    fn write(&mut self, place: u32, bytes: &[u8]) -> Result<(), Miss> {
        let written = self.memory.write(&mut self.store, place as usize, bytes);
        written.map_err(|_| Miss::Broken)
    }

    /// The engine hears when the time is over. When it does not end after that, it is left as it is, and never asked again.
    fn call<Takes: WasmParams, Gives: WasmResults>(
        &mut self,
        name: &str,
        takes: Takes,
        allowed: &Allowance,
    ) -> Result<Gives, Miss> {
        let call = self.instance.get_typed_func(&self.store, name);
        let mut state = call.and_then(|call| call.call_resumable(&mut self.store, takes));
        loop {
            match state.map_err(broken)? {
                TypedResumableCall::Finished(gives) => return Ok(gives),
                TypedResumableCall::OutOfFuel(paused) => {
                    self.look_at_clock(allowed)?;
                    let portion = paused.required_fuel().max(PORTION);
                    self.store.set_fuel(portion).map_err(broken)?;
                    state = paused.resume(&mut self.store);
                }
                // untested: only something imported could pause it here, and the engine imports nothing
                TypedResumableCall::HostTrap(_) => return Err(Miss::Broken),
            }
        }
    }

    fn look_at_clock(&mut self, allowed: &Allowance) -> Result<(), Miss> {
        if self.is_over.load(Ordering::Relaxed) || allowed.is_hopeless(self.clock) {
            return Err(Miss::Stuck);
        }
        if self.late != 0 && allowed.is_over(self.clock) {
            self.write(self.late, &1_i32.to_le_bytes())?;
        }
        Ok(())
    }
}

/// The engine ended itself: a mistake in it, or no memory where it needs some. That says nothing to the person who sings.
fn broken(_: Error) -> Miss {
    Miss::Broken
}

/// All scripts share it. Each has a memory of its own.
pub fn module() -> &'static Module {
    static MODULE: OnceLock<Module> = OnceLock::new();
    MODULE.get_or_init(|| {
        let mut config = Config::default();
        config
            .consume_fuel(true)
            // Any other way counts the translation as steps, and a call that has none left for that cannot go on.
            .compilation_mode(CompilationMode::Eager)
            .set_max_recursion_depth(10_000);
        Module::new(&Engine::new(&config), QUICKJS).expect("the engine is ours")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_those_of_the_engine() {
        let (glue, build) = (
            include_str!("engine/glue.c"),
            include_str!("engine/build.sh"),
        );
        let longest = format!("#define LONGEST ({} * 1024)", LONGEST_ANSWER / 1024);
        assert!(glue.contains(&longest));
        let most = format!(
            "--max-memory=$(({} * 1024 * 1024))",
            MOST_MEMORY / 1024 / 1024
        );
        assert!(build.contains(&most));
    }

    #[test]
    fn an_engine_that_cannot_go_on_says_so() {
        let (clock, is_over) = (Clock::default(), AtomicBool::new(false));
        let allowed = Allowance::new(&clock, Duration::from_secs(60));
        let mut script = ScriptBox::new(&clock, &is_over, &allowed).unwrap();
        let nothing: Result<(), _> = script.call("nothing", (), &allowed);
        assert_eq!(nothing, Err(Miss::Broken));
        // A place and a length outside of its memory.
        for answer in [u64::MAX, u64::from(u32::MAX), 0] {
            assert_eq!(script.read_answer(answer, false), Err(Miss::Broken));
        }
        assert_eq!(script.write(u32::MAX, &[0]), Err(Miss::Broken));
        assert!(Miss::Broken.needs_fresh_box());
    }

    #[test]
    fn an_answer_that_was_not_stopped_can_still_be_late() {
        let (clock, is_over) = (Clock::default(), AtomicBool::new(false));
        let allowed = Allowance::new(&clock, Duration::from_secs(60));
        let mut script = ScriptBox::new(&clock, &is_over, &allowed).unwrap();
        script
            .load("function hear() { return {}; }", &allowed)
            .unwrap();
        assert!(matches!(script.hear("{}", &allowed), Ok(Some(_))));
        // The engine looks only now and then, and this is over before.
        let nothing = Allowance {
            time: Duration::ZERO,
            ..Allowance::new(&clock, Duration::ZERO)
        };
        assert_eq!(script.hear("{}", &nothing), Err(Miss::Late));
        // It is not late for good.
        assert!(matches!(script.hear("{}", &allowed), Ok(Some(_))));
    }

    #[test]
    fn it_is_hopeless_when_both_clocks_say_so() {
        use std::sync::{Arc, atomic::AtomicU64};
        let start = Instant::now();
        let times = Arc::new([const { AtomicU64::new(0) }; 2]);
        let read = |which: usize| {
            let times = times.clone();
            move || Duration::from_millis(times[which].load(Ordering::Relaxed))
        };
        let (wall, worked) = (read(0), read(1));
        let clock = Clock {
            wall: Arc::new(move || start + wall()),
            worked: Arc::new(worked),
        };
        let allowed = Allowance {
            time: Duration::from_millis(50),
            ..Allowance::new(&clock, Duration::ZERO)
        };
        let at = |wall: u64, worked: u64| {
            times[0].store(wall, Ordering::Relaxed);
            times[1].store(worked, Ordering::Relaxed);
            (allowed.is_over(&clock), allowed.is_hopeless(&clock))
        };
        assert_eq!(at(5000, 49), (false, false));
        assert_eq!(at(5000, 50), (true, false));
        assert_eq!(at(5000, 299), (true, false));
        assert_eq!(at(1999, 300), (true, false));
        assert_eq!(at(2000, 300), (true, true));
    }
}
