//! How much a plugin can hold while it runs.
//!
//! `wasmi` has limits of its own, but they end a plugin also when only a portion of its steps is used up inside of
//! `memory.grow`, where it has to go on with the next one.

use wasmi::{
    ResourceLimiter,
    errors::{LimiterError, MemoryError},
};

/// For everything that a plugin holds while it reads one file, in bytes.
pub const MAX_MEMORY: usize = 64 * 1024 * 1024;
/// The places in the table of calls.
const MAX_TABLE: usize = 100_000;

#[derive(Default)]
pub struct Limits {
    /// The computer itself had no memory left. The plugin only hears that it got none, and most end themselves then.
    pub is_computer_full: bool,
}

/// What does not fit ends the plugin. Without that it goes on without the memory, and fails later for another reason.
fn fits(desired: usize, most: usize) -> Result<bool, LimiterError> {
    if desired > most {
        return Err(LimiterError::ResourceLimiterDeniedAllocation);
    }
    Ok(true)
}

type Most = Option<usize>;

impl ResourceLimiter for Limits {
    fn memory_growing(&mut self, _: usize, to: usize, _: Most) -> Result<bool, LimiterError> {
        fits(to, MAX_MEMORY)
    }

    fn memory_grow_failed(&mut self, error: &MemoryError) -> Result<(), LimiterError> {
        self.is_computer_full |= matches!(error, MemoryError::OutOfSystemMemory);
        Ok(())
    }

    fn table_growing(&mut self, _: usize, to: usize, _: Most) -> Result<bool, LimiterError> {
        fits(to, MAX_TABLE)
    }

    fn instances(&self) -> usize {
        1
    }

    fn tables(&self) -> usize {
        1
    }

    fn memories(&self) -> usize {
        1
    }
}
