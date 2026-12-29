//! The first way: QuickJS as WebAssembly, in the closed box of the plugins. `engine/build.sh` makes the file.

use std::{
    sync::OnceLock,
    time::{Duration, Instant},
};

use serde_json::Value;

use wasmi::{
    CompilationMode, Config, Engine as Wasm, Error, Instance, Linker, Memory, Module, Store,
    TypedResumableCall, WasmParams, WasmResults,
};

use super::{
    engine::{Clock, Engine, FIRST, Failure, GRACE, LOAD},
    values,
};

const QUICKJS: &[u8] = include_bytes!("engine/quickjs.wasm");

/// The steps between two looks at the clock. They say little about the time: one round of an empty loop in JavaScript is
/// 150,000 of them, and takes half a microsecond. So a script has a limit in time and none in steps.
const PORTION: u64 = 1_000_000;

/// The first byte of an answer, as in `glue.c`.
const PICTURE: u8 = 1;
const THROWN: u8 = 2;

pub struct InBox {
    store: Store<()>,
    instance: Instance,
    memory: Memory,
    clock: Clock,
    /// Where the engine looks whether it should end.
    late: u32,
}

impl InBox {
    pub fn new(clock: Clock) -> Result<Self, Failure> {
        let module = module();
        let mut store = Store::new(module.engine(), ());
        // Nothing is given to it here, and it asks for nothing.
        let instance = Linker::new(module.engine())
            .instantiate_and_start(&mut store, module)
            .map_err(broken)?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or(Failure::Broken)?;
        let mut this = Self {
            store,
            instance,
            memory,
            clock,
            late: 0,
        };
        let end = (this.clock)() + LOAD;
        this.call::<_, ()>("_initialize", (), end)?;
        this.late = this.call("late", (), end)?;
        if this.call::<_, i32>("open", (), end)? == 0 {
            return Err(Failure::Broken);
        }
        Ok(this)
    }

    /// Hands a text over and gives back what comes out.
    fn ask(&mut self, name: &str, text: &str, end: Instant) -> Result<Option<Value>, Failure> {
        let length = u32::try_from(text.len()).map_err(|_| Failure::Broken)?;
        let place: u32 = self.call("space", length + 1, end)?;
        let bytes = [text.as_bytes(), &[0]].concat();
        self.write(place, &bytes)?;
        let answer: u64 = self.call(name, (place, length), end)?;
        let is_late = (self.clock)() >= end;
        self.write(self.late, &[0; 4])?;

        let (place, length) = ((answer >> 32) as usize, answer as u32 as usize);
        let memory = self.memory.data(&self.store);
        let answer = memory.get(place..).and_then(|rest| rest.get(..length));
        let (kind, answer) = answer
            .and_then(<[u8]>::split_first)
            .ok_or(Failure::Broken)?;
        let failure = Failure::thrown(&String::from_utf8_lossy(answer));
        match *kind {
            // A full memory makes everything slow, so it says more than that the answer is late.
            THROWN if !is_late || failure == Failure::TooMuchMemory => Err(failure),
            _ if is_late => Err(Failure::Late),
            PICTURE => values::read(answer).map(Some).ok_or(Failure::Broken),
            _ => Ok(None),
        }
    }

    fn write(&mut self, place: u32, bytes: &[u8]) -> Result<(), Failure> {
        let written = self.memory.write(&mut self.store, place as usize, bytes);
        written.map_err(|_| Failure::Broken)
    }

    /// The engine hears at `end` that it is late. When it is still at work a little later, it is left as it is, and never
    /// asked again.
    fn call<Takes: WasmParams, Gives: WasmResults>(
        &mut self,
        name: &str,
        takes: Takes,
        end: Instant,
    ) -> Result<Gives, Failure> {
        let call = self.instance.get_typed_func(&self.store, name);
        let mut state = call.and_then(|call| call.call_resumable(&mut self.store, takes));
        loop {
            match state.map_err(broken)? {
                TypedResumableCall::Finished(gives) => return Ok(gives),
                TypedResumableCall::OutOfFuel(paused) => {
                    let now = (self.clock)();
                    if now >= end + GRACE {
                        return Err(Failure::Stuck);
                    }
                    if now >= end && self.late != 0 {
                        self.write(self.late, &1_i32.to_le_bytes())?;
                    }
                    let portion = paused.required_fuel().max(PORTION);
                    self.store.set_fuel(portion).map_err(broken)?;
                    state = paused.resume(&mut self.store);
                }
                TypedResumableCall::HostTrap(_) => return Err(Failure::Broken),
            }
        }
    }
}

impl Engine for InBox {
    fn load(&mut self, script: &str) -> Result<(), Failure> {
        let end = (self.clock)() + LOAD;
        self.ask("run", FIRST, end)?;
        self.ask("run", script, end).map(|_| ())
    }

    fn hear(&mut self, event: &str, time: Duration) -> Result<Option<Value>, Failure> {
        let end = (self.clock)() + time;
        self.ask("hear", event, end)
    }
}

/// The error of `wasmi` says nothing to the person who sings, but something to who makes the engine.
fn broken(error: Error) -> Failure {
    eprintln!("the closed box: {error}");
    Failure::Broken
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
        Module::new(&Wasm::new(&config), QUICKJS).expect("the engine is translated")
    })
}
