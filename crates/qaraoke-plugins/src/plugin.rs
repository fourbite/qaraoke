//! Loads a plugin, and hands it one file at a time.

use std::{
    fs::{self, File},
    io::{self, Read},
    ops::Range,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use wasmi::{
    CompilationMode, Config, EnforcedLimits, Engine, Error, ExternType, Instance, Linker, Module,
    Store, TrapCode, TypedResumableCall, WasmParams, WasmResults,
};

use crate::{
    About,
    api::{
        CUR, ERROR, KAR, LYR, MEMORY, MID, Part, READ, SECTION, SPACE, read_parts, split_answer,
        write_parts,
    },
    limits::Limits,
};

/// How each WebAssembly file starts: its name and version 1.
const HEAD: &[u8] = b"\0asm\x01\0\0\0";
/// The kind of a section with a name of its own.
const CUSTOM: u8 = 0;
/// The kind of the section with what the memory holds from the start.
const DATA: u8 = 11;

const MAX_FILE: usize = 16 * 1024 * 1024;
/// All sections but the data and those with a name. Translated, they can take over a hundred times as much memory.
const MAX_CODE: usize = 1024 * 1024;
/// A little more than the three parts of an NCN song together. The readers of the parts have limits of their own.
const MAX_ANSWER: usize = 5 * 1024 * 1024;
/// In characters.
const MAX_REASON: usize = 200;
/// docs/plugins.md says how this was found.
pub const MAX_STEPS: u64 = 200_000_000;
/// The steps between two looks at whether the answer is still wanted. The slowest ones take a tenth of a second.
const PORTION: u64 = 1_000_000;

/// Why a file is not taken as a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It has more than 16 MB.
    TooLarge,
    /// It does not start like WebAssembly, or its end is missing.
    NotWebAssembly,
    /// It has more than 1 MB besides its data and the sections with a name.
    TooMuchCode,
    /// It looks like WebAssembly, but is broken inside, needs a feature that is not there, such as SIMD or exceptions, has a
    /// start function, or has far more functions and other things than a reader needs.
    Unsupported,
    NoSection,
    /// The section with the name cannot be read.
    BadSection,
    OtherApi(u64),
    /// It opens a kind of file that Qaraoke reads itself.
    OpensOurs(String),
    /// It wants something from outside.
    Imports,
    /// This call or the memory is not there, or is of another kind.
    Missing(&'static str),
    /// It wants more memory than there is from the start, or its data lies outside of it.
    CannotStart,
}

/// Why a plugin did not read a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Nobody wants the answer any more. This says nothing about the plugin or the file.
    Cancelled,
    TooManySteps,
    TooMuchMemory,
    /// The computer itself has no memory left. This says nothing about the plugin or the file either.
    NoFreeMemory,
    /// It ended itself, or calls went too deep.
    Stopped,
    /// The place for the file or the answer is not in its memory.
    OutsideMemory,
    TooLong,
    /// The answer is not one song and not a reason.
    WrongParts,
    /// The reason of the plugin, up to 200 characters. It can hold every character.
    Refused(String),
}

impl Failure {
    /// A short code for the log. The app has a text for each.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cancelled => "plugin-off",
            Self::TooManySteps => "plugin-steps",
            Self::TooMuchMemory => "plugin-memory",
            Self::NoFreeMemory => "no-free-memory",
            Self::Stopped => "plugin-stopped",
            Self::OutsideMemory | Self::TooLong | Self::WrongParts => "plugin-answer",
            Self::Refused(_) => "plugin-refused",
        }
    }
}

/// A song in files that Qaraoke reads itself. Nobody has looked into them yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Files {
    Kar(Vec<u8>),
    Ncn {
        mid: Vec<u8>,
        lyr: Vec<u8>,
        cur: Vec<u8>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub result: Result<Files, Failure>,
    /// The same for the same plugin and file on every computer, unless it was cancelled.
    pub steps: u64,
    /// The bytes of its memory at the end, which is the most it had, because that never gets smaller.
    pub memory: usize,
}

#[derive(Debug)]
pub struct Plugin {
    module: Module,
    about: About,
}

impl Plugin {
    /// The content of a `.wasm` file. Of one that is too large it is only as much as [`Plugin::new`] needs to refuse it.
    pub fn read_file(file: &Path) -> io::Result<Vec<u8>> {
        // Opening a pipe would wait for a writer that may never come.
        if !fs::metadata(file)?.is_file() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let mut content = Vec::new();
        let mut file = File::open(file)?.take(MAX_FILE as u64 + 1);
        file.read_to_end(&mut content)?;
        Ok(content)
    }

    /// Takes the content of a `.wasm` file. All of it is translated here, so that a song never waits for that.
    pub fn new(file: &[u8]) -> Result<Self, Refusal> {
        if file.len() > MAX_FILE {
            return Err(Refusal::TooLarge);
        }
        // This comes first, because a plugin for a later API can hold what is not understood here.
        let about = Self::about_in(file)?;
        check_size_of_code(file)?;
        let module = Module::new(&engine(), file).map_err(|_| Refusal::Unsupported)?;
        if module.imports().len() > 0 {
            return Err(Refusal::Imports);
        }
        check_exports(&module)?;
        let plugin = Self { module, about };
        plugin.start().map_err(|_| Refusal::CannotStart)?;
        Ok(plugin)
    }

    /// What the content of a `.wasm` file says about itself. Nothing is translated for that, so it says nothing about whether
    /// the rest fits.
    pub fn about_in(file: &[u8]) -> Result<About, Refusal> {
        About::read(find_section(file)?)
    }

    /// Whether a file is meant to be a plugin of this kind.
    pub fn is_one(file: &[u8]) -> bool {
        file.starts_with(&HEAD[..4])
    }

    pub fn about(&self) -> &About {
        &self.about
    }

    /// Hands over the files of one song, each with its ending as the name. It takes about a second at most for ordinary
    /// work, but a plugin that is made to be slow can take many. When `cancelled` becomes true, it ends soon after.
    pub fn read(&self, files: &[Part], cancelled: &AtomicBool) -> Reading {
        self.read_within(MAX_STEPS, files, cancelled)
    }

    pub(crate) fn read_within(
        &self,
        steps: u64,
        files: &[Part],
        cancelled: &AtomicBool,
    ) -> Reading {
        match self.start() {
            Ok((store, instance)) => {
                let mut run = Run {
                    store,
                    instance,
                    waiting: steps,
                    cancelled,
                };
                let result = run.ask(files);
                let result = result.map_err(|failure| run.blame(failure));
                Reading {
                    result,
                    steps: steps - run.left(),
                    memory: run.memory(),
                }
            }
            // untested: it started when it was added, so only a computer without free memory gets here
            Err(_) => Reading {
                result: Err(Failure::NoFreeMemory),
                steps: 0,
                memory: 0,
            },
        }
    }

    /// Every file gets a store of its own, so nothing stays from the one before. It has no steps yet.
    fn start(&self) -> Result<(Store<Limits>, Instance), Error> {
        let mut store = Store::new(self.module.engine(), Limits::default());
        store.limiter(|limits| limits);
        let linker = Linker::new(self.module.engine());
        let instance = linker.instantiate_and_start(&mut store, &self.module)?;
        Ok((store, instance))
    }
}

/// A plugin at work on one file.
struct Run<'a> {
    store: Store<Limits>,
    instance: Instance,
    /// The steps that the store did not get yet.
    waiting: u64,
    cancelled: &'a AtomicBool,
}

impl Run<'_> {
    fn ask(&mut self, files: &[Part]) -> Result<Files, Failure> {
        let input = write_parts(files).ok_or(Failure::TooMuchMemory)?;
        let length = u32::try_from(input.len()).map_err(|_| Failure::TooMuchMemory)?;
        let place: u32 = self.call(SPACE, length)?;
        let memory = self
            .instance
            .get_memory(&self.store, MEMORY)
            .ok_or(Failure::OutsideMemory)?;
        memory
            .write(&mut self.store, place as usize, &input)
            .map_err(|_| Failure::OutsideMemory)?;
        let answer = self.call(READ, (place, length))?;
        read_answer(find_answer(memory.data(&self.store), answer)?)
    }

    /// The call pauses each time the store has no steps left, also at its start.
    fn call<Takes: WasmParams, Gives: WasmResults>(
        &mut self,
        name: &str,
        takes: Takes,
    ) -> Result<Gives, Failure> {
        let call = self.instance.get_typed_func(&self.store, name);
        let mut state = call.and_then(|call| call.call_resumable(&mut self.store, takes));
        loop {
            match state.map_err(|error| failure(&error))? {
                TypedResumableCall::Finished(gives) => return Ok(gives),
                TypedResumableCall::OutOfFuel(paused) => {
                    self.hand_out_steps(paused.required_fuel())?;
                    state = paused.resume(&mut self.store);
                }
                // untested: only something imported could pause it here, and a plugin imports nothing
                TypedResumableCall::HostTrap(_) => return Err(Failure::Stopped),
            }
        }
    }

    /// Gives the store its next portion, or more when the next step alone needs `needed`, such as a large copy.
    fn hand_out_steps(&mut self, needed: u64) -> Result<(), Failure> {
        if self.cancelled.load(Ordering::Relaxed) {
            return Err(Failure::Cancelled);
        }
        let left = self.left();
        if left < needed {
            return Err(Failure::TooManySteps);
        }
        let portion = needed.max(PORTION).min(left);
        self.waiting = left - portion;
        // untested: this fails only where steps are not counted
        self.store
            .set_fuel(portion)
            .map_err(|error| failure(&error))
    }

    /// Without memory on the computer, no other failure says anything about the plugin.
    fn blame(&self, failure: Failure) -> Failure {
        match failure {
            Failure::Cancelled => failure,
            _ if self.store.data().is_computer_full => Failure::NoFreeMemory,
            _ => failure,
        }
    }

    fn memory(&self) -> usize {
        let memory = self.instance.get_memory(&self.store, MEMORY);
        memory.map_or(0, |memory| memory.data_size(&self.store))
    }

    fn left(&self) -> u64 {
        self.waiting + self.store.get_fuel().unwrap_or(0)
    }
}

/// Looks for our section, and into nothing else.
fn find_section(file: &[u8]) -> Result<&[u8], Refusal> {
    for section in sections(file)? {
        let (kind, content) = section?;
        if kind == CUSTOM {
            let name = find_counted(content).ok_or(Refusal::NotWebAssembly)?;
            if content[name.clone()] == *SECTION.as_bytes() {
                return Ok(&content[name.end..]);
            }
        }
    }
    Err(Refusal::NoSection)
}

fn check_size_of_code(file: &[u8]) -> Result<(), Refusal> {
    let mut size = 0;
    for section in sections(file)? {
        let (kind, content) = section?;
        if ![CUSTOM, DATA].contains(&kind) {
            size += content.len();
        }
    }
    if size > MAX_CODE {
        return Err(Refusal::TooMuchCode);
    }
    Ok(())
}

/// The kind and the content of each section.
fn sections(file: &[u8]) -> Result<impl Iterator<Item = Result<(u8, &[u8]), Refusal>>, Refusal> {
    let mut rest = file.strip_prefix(HEAD).ok_or(Refusal::NotWebAssembly)?;
    Ok(std::iter::from_fn(move || {
        let (&kind, counted) = rest.split_first()?;
        let Some(place) = find_counted(counted) else {
            rest = &[];
            return Some(Err(Refusal::NotWebAssembly));
        };
        rest = &counted[place.end..];
        Some(Ok((kind, &counted[place])))
    }))
}

/// Finds the bytes that the number in front of them counts. It has 7 bits in each byte, the lowest first.
fn find_counted(bytes: &[u8]) -> Option<Range<usize>> {
    let last = bytes.iter().take(5).position(|byte| byte & 0x80 == 0)?;
    let digits = bytes[..=last].iter().rev();
    let length = digits.fold(0, |sum, byte| (sum << 7) + u64::from(byte & 0x7F));
    let start = last + 1;
    let end = start.checked_add(usize::try_from(length).ok()?)?;
    (end <= bytes.len()).then_some(start..end)
}

fn engine() -> Engine {
    let mut config = Config::default();
    config
        .consume_fuel(true)
        // The default translates a function when it is called first, and counts that as steps of the first song.
        .compilation_mode(CompilationMode::Eager)
        .allow_start_fn(false)
        .ignore_custom_sections(true)
        // With these, a few bytes can become a thousand. No language needs them unless it is told to use them.
        .wasm_multi_value(false)
        .wasm_extended_const(false)
        // Files that are made to be slow to translate. This also allows only one memory, and the limit is for each.
        .enforced_limits(EnforcedLimits::strict());
    Engine::new(&config)
}

fn check_exports(module: &Module) -> Result<(), Refusal> {
    let is_call = |name, takes: &[_], gives: &[_]| match module.get_export(name) {
        Some(ExternType::Func(call)) => call.params() == takes && call.results() == gives,
        _ => false,
    };
    use wasmi::ValType::{I32, I64};
    if !matches!(module.get_export(MEMORY), Some(ExternType::Memory(_))) {
        Err(Refusal::Missing(MEMORY))
    } else if !is_call(SPACE, &[I32], &[I32]) {
        Err(Refusal::Missing(SPACE))
    } else if !is_call(READ, &[I32, I32], &[I64]) {
        Err(Refusal::Missing(READ))
    } else {
        Ok(())
    }
}

fn failure(error: &Error) -> Failure {
    match error.as_trap_code() {
        Some(TrapCode::GrowthOperationLimited) => Failure::TooMuchMemory,
        Some(TrapCode::OutOfSystemMemory) => Failure::NoFreeMemory,
        _ => Failure::Stopped,
    }
}

/// Finds the answer, and looks at its length before anything else.
fn find_answer(memory: &[u8], answer: u64) -> Result<&[u8], Failure> {
    let (place, length) = split_answer(answer);
    let rest = memory.get(place as usize..);
    match rest.and_then(|rest| rest.get(..length as usize)) {
        Some(answer) if answer.len() <= MAX_ANSWER => Ok(answer),
        Some(_) => Err(Failure::TooLong),
        None => Err(Failure::OutsideMemory),
    }
}

fn read_answer(answer: &[u8]) -> Result<Files, Failure> {
    let mut parts = read_parts(answer).ok_or(Failure::WrongParts)?;
    // The order of the parts says nothing.
    parts.sort_unstable_by_key(|(name, _)| *name);
    match parts[..] {
        [(KAR, kar)] => Ok(Files::Kar(kar.to_vec())),
        [(CUR, cur), (LYR, lyr), (MID, mid)] => Ok(Files::Ncn {
            mid: mid.to_vec(),
            lyr: lyr.to_vec(),
            cur: cur.to_vec(),
        }),
        [(ERROR, reason)] => Err(match str::from_utf8(reason) {
            Ok(reason) => Failure::Refused(reason.chars().take(MAX_REASON).collect()),
            Err(_) => Failure::WrongParts,
        }),
        _ => Err(Failure::WrongParts),
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;
    use crate::test_plugins::{MEMORY, SPACE, WANTED, read_call, text_with, wasm};

    #[test]
    fn a_computer_without_free_memory_is_not_the_fault_of_a_plugin() {
        for (trap, expected) in [
            (TrapCode::OutOfSystemMemory, Failure::NoFreeMemory),
            (TrapCode::GrowthOperationLimited, Failure::TooMuchMemory),
            (TrapCode::UnreachableCodeReached, Failure::Stopped),
        ] {
            assert_eq!(failure(&Error::from(trap)), expected);
        }
    }

    #[test]
    fn a_file_shows_at_its_start_what_it_is_meant_to_be() {
        assert!(Plugin::is_one(b"\0asm and more"));
        assert!(!Plugin::is_one(b"PK\x03\x04") && !Plugin::is_one(b"\0as"));
    }

    #[test]
    fn a_plugin_that_got_no_memory_and_ends_itself_is_not_blamed() {
        use wasmi::{ResourceLimiter, errors::MemoryError};

        let text = text_with(&[MEMORY, SPACE, &read_call("unreachable")]);
        let plugin = Plugin::new(&wasm(&text)).unwrap();
        let blamed = |error: &MemoryError, failure| {
            let (mut store, instance) = plugin.start().unwrap();
            store.data_mut().memory_grow_failed(error).unwrap();
            let run = Run {
                store,
                instance,
                waiting: 0,
                cancelled: &WANTED,
            };
            run.blame(failure)
        };
        let full = MemoryError::OutOfSystemMemory;
        assert_eq!(blamed(&full, Failure::Stopped), Failure::NoFreeMemory);
        assert_eq!(blamed(&full, Failure::Cancelled), Failure::Cancelled);
        let too_much = MemoryError::OutOfBoundsGrowth;
        assert_eq!(blamed(&too_much, Failure::Stopped), Failure::Stopped);
    }
}
