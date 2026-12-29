//! Loads a plugin, and hands it one file at a time.

use std::ops::Range;

use wasmi::{
    CompilationMode, Config, EnforcedLimits, Engine, Error, ExternType, Instance, Linker, Module,
    Store, StoreLimits, StoreLimitsBuilder, TrapCode, WasmParams, WasmResults, errors::ErrorKind,
};

use crate::{
    About,
    api::{
        CUR, ERROR, KAR, LYR, MEMORY, MID, Part, READ, SECTION, SPACE, read_parts, split_answer,
        write_parts,
    },
};

/// How each WebAssembly file starts: its name and version 1.
const HEAD: &[u8] = b"\0asm\x01\0\0\0";
/// The kind of a section with a name of its own.
const CUSTOM: u8 = 0;

const MAX_FILE: usize = 16 * 1024 * 1024;
const MAX_MEMORY: usize = 64 * 1024 * 1024;
/// The places in the table of calls.
const MAX_TABLE: usize = 100_000;
/// A little more than the three parts of an NCN song together. The readers of the parts have limits of their own.
const MAX_ANSWER: usize = 5 * 1024 * 1024;
/// In characters.
const MAX_REASON: usize = 200;
/// docs/plugins.md says how this was found.
const MAX_STEPS: u64 = 200_000_000;

/// Why a file is not taken as a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// It has more than 16 MB.
    TooLarge,
    NotWebAssembly,
    /// It is WebAssembly, but has a start function, or far more functions and other things than a reader needs.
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
    TooManySteps,
    TooMuchMemory,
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
    /// The same for the same plugin and file on every computer.
    pub steps: u64,
}

#[derive(Debug)]
pub struct Plugin {
    module: Module,
    about: About,
}

impl Plugin {
    /// Takes the content of a `.wasm` file. All of it is translated here, so that a song never waits for that.
    pub fn new(file: &[u8]) -> Result<Self, Refusal> {
        if file.len() > MAX_FILE {
            return Err(Refusal::TooLarge);
        }
        // This comes first, because a plugin for a later API can hold what is not understood here.
        let about = About::read(find_section(file)?)?;
        let module = Module::new(&engine(), file).map_err(|error| refusal(&error))?;
        if module.imports().len() > 0 {
            return Err(Refusal::Imports);
        }
        check_exports(&module)?;
        let plugin = Self { module, about };
        plugin.start(0).map_err(|_| Refusal::CannotStart)?;
        Ok(plugin)
    }

    pub fn about(&self) -> &About {
        &self.about
    }

    /// Hands over the files of one song, each with its ending as the name. It can take about a second.
    pub fn read(&self, files: &[Part]) -> Reading {
        self.read_within(MAX_STEPS, files)
    }

    pub(crate) fn read_within(&self, steps: u64, files: &[Part]) -> Reading {
        let started = self.start(steps);
        let (result, left) = match started {
            Ok((mut store, instance)) => {
                let result = ask(&mut store, instance, files);
                (result, store.get_fuel().unwrap_or(0))
            }
            // untested: it started when it was added, so only a computer without free memory gets here
            Err(error) => (Err(failure(&error)), steps),
        };
        Reading {
            result,
            steps: steps - left,
        }
    }

    /// Every file gets a store of its own, so nothing stays from the one before.
    fn start(&self, steps: u64) -> Result<(Store<StoreLimits>, Instance), Error> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(MAX_MEMORY)
            .table_elements(MAX_TABLE)
            .tables(1)
            // Without this the plugin goes on without the memory, and fails later for another reason.
            .trap_on_grow_failure(true)
            .build();
        let mut store = Store::new(self.module.engine(), limits);
        store.limiter(|limits| limits);
        store.set_fuel(steps)?;
        let linker = Linker::new(self.module.engine());
        let instance = linker.instantiate_and_start(&mut store, &self.module)?;
        Ok((store, instance))
    }
}

/// Looks for our section, and into nothing else.
fn find_section(file: &[u8]) -> Result<&[u8], Refusal> {
    let mut rest = file.strip_prefix(HEAD).ok_or(Refusal::NotWebAssembly)?;
    while let Some((&kind, counted)) = rest.split_first() {
        let place = find_counted(counted).ok_or(Refusal::NotWebAssembly)?;
        rest = &counted[place.end..];
        if kind == CUSTOM {
            let section = &counted[place];
            let name = find_counted(section).ok_or(Refusal::NotWebAssembly)?;
            let content = &section[name.end..];
            if section[name] == *SECTION.as_bytes() {
                return Ok(content);
            }
        }
    }
    Err(Refusal::NoSection)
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
        // Files that are made to be slow to translate. This also allows only one memory, and the limit is for each.
        .enforced_limits(EnforcedLimits::strict());
    Engine::new(&config)
}

fn refusal(error: &Error) -> Refusal {
    match error.kind() {
        ErrorKind::Translation(_)
        | ErrorKind::UserLimits(_)
        | ErrorKind::ImplementationLimits(_) => Refusal::Unsupported,
        _ => Refusal::NotWebAssembly,
    }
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

fn ask(
    store: &mut Store<StoreLimits>,
    instance: Instance,
    files: &[Part],
) -> Result<Files, Failure> {
    let input = write_parts(files).ok_or(Failure::TooMuchMemory)?;
    let length = u32::try_from(input.len()).map_err(|_| Failure::TooMuchMemory)?;
    let place: u32 = call(store, instance, SPACE, length)?;
    let memory = instance
        .get_memory(&*store, MEMORY)
        .ok_or(Failure::OutsideMemory)?;
    memory
        .write(&mut *store, place as usize, &input)
        .map_err(|_| Failure::OutsideMemory)?;
    let answer = call(store, instance, READ, (place, length))?;
    read_answer(find_answer(memory.data(&*store), answer)?)
}

fn call<Takes: WasmParams, Gives: WasmResults>(
    store: &mut Store<StoreLimits>,
    instance: Instance,
    name: &str,
    takes: Takes,
) -> Result<Gives, Failure> {
    let call = instance.get_typed_func(&*store, name);
    call.and_then(|call| call.call(store, takes))
        .map_err(|error| failure(&error))
}

fn failure(error: &Error) -> Failure {
    match error.as_trap_code() {
        Some(TrapCode::OutOfFuel) => Failure::TooManySteps,
        Some(TrapCode::GrowthOperationLimited | TrapCode::OutOfSystemMemory) => {
            Failure::TooMuchMemory
        }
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
