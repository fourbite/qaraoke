//! How much memory this process uses.

/// In bytes, as the system counts it for the user: with what it has compressed or moved to the disk, which
/// other numbers leave out. `None` on a system where nobody has done this yet.
#[cfg(target_os = "macos")]
pub fn used() -> Option<u64> {
    use std::ffi::{c_int, c_void};

    /// `rusage_info_v0` in `sys/resource.h`.
    #[repr(C)]
    #[derive(Default)]
    struct Usage {
        id: [u8; 16],
        before: [u64; 7],
        footprint: u64,
        after: [u64; 2],
    }

    unsafe extern "C" {
        fn proc_pid_rusage(process: c_int, version: c_int, usage: *mut c_void) -> c_int;
    }

    let mut usage = Usage::default();
    let process = c_int::try_from(std::process::id()).ok()?;
    // SAFETY: version 0 fills in exactly this struct.
    let result = unsafe { proc_pid_rusage(process, 0, (&raw mut usage).cast()) };
    (result == 0).then_some(usage.footprint)
}

#[cfg(not(target_os = "macos"))]
pub fn used() -> Option<u64> {
    None
}
