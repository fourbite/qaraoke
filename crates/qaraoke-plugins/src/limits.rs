//! How much a plugin can hold while it runs.
//!
//! `wasmi` has limits of its own, but they end a plugin also when only a portion of its steps is used up inside of
//! `memory.grow`, where it has to go on with the next one.

use wasmi::{
    ResourceLimiter,
    errors::{LimiterError, MemoryError, TableError},
};

const MAX_MEMORY: usize = 64 * 1024 * 1024;
/// The places in the table of calls.
const MAX_TABLE: usize = 100_000;

/// What does not fit ends the plugin. Without that it goes on without the memory, and fails later for another reason.
const DENIED: Result<bool, LimiterError> = Err(LimiterError::ResourceLimiterDeniedAllocation);

pub struct Limits;

impl ResourceLimiter for Limits {
    fn memory_growing(
        &mut self,
        _: usize,
        desired: usize,
        _: Option<usize>,
    ) -> Result<bool, LimiterError> {
        if desired > MAX_MEMORY {
            return DENIED;
        }
        Ok(true)
    }

    fn table_growing(
        &mut self,
        _: usize,
        desired: usize,
        _: Option<usize>,
    ) -> Result<bool, LimiterError> {
        if desired > MAX_TABLE {
            return DENIED;
        }
        Ok(true)
    }

    fn memory_grow_failed(&mut self, error: &MemoryError) -> Result<(), LimiterError> {
        match error {
            MemoryError::OutOfFuel { .. } => Ok(()),
            _ => DENIED.map(|_| ()),
        }
    }

    fn table_grow_failed(&mut self, error: &TableError) -> Result<(), LimiterError> {
        match error {
            TableError::OutOfFuel { .. } => Ok(()),
            _ => DENIED.map(|_| ()),
        }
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
