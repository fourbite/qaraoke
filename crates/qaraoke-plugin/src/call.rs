//! The two calls of a plugin, without their names.

use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::{Files, Reason, Song, files::answer};

/// Holds the bytes that the app and the plugin hand to each other. [`reader!`](crate::reader) makes one.
///
/// The app writes into the memory of the plugin from outside, where it was told that there is room. So the bytes stay here
/// until they are used, and nothing has to be read through a pointer.
#[derive(Default)]
pub struct Exchange(Mutex<Vec<u8>>);

impl Exchange {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// Makes room for the files of a song, and says where.
    pub fn space(&self, length: usize) -> usize {
        let mut bytes = self.bytes();
        *bytes = vec![0; length];
        bytes.as_mut_ptr().expose_provenance()
    }

    /// Reads the files that are there now. Gives the place of the answer in the upper half, and its length in the lower one.
    pub fn read(&self, read: fn(&Files) -> Result<Song, Reason>) -> u64 {
        let mut bytes = self.bytes();
        *bytes = answer(&bytes, read);
        join_answer(bytes.as_ptr().expose_provenance(), bytes.len())
    }

    fn bytes(&self) -> MutexGuard<'_, Vec<u8>> {
        // A plugin has one thread, and ends when something panics.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// In WebAssembly, a place and a length have 32 bits.
fn join_answer(place: usize, length: usize) -> u64 {
    ((place as u64) << 32) | length as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{read_parts, split_answer, write_parts};

    #[test]
    fn the_app_splits_what_is_joined_here() {
        let answer = join_answer(0x8000_0001, 0xFFFF_FFFE);
        assert_eq!(split_answer(answer), (0x8000_0001, 0xFFFF_FFFE));
    }

    #[test]
    fn what_is_written_into_the_space_is_read() {
        let exchange = Exchange::new();
        let input = write_parts(&[("lrc", b"la la")]).unwrap();
        let place = exchange.space(input.len());
        assert_eq!(*exchange.bytes(), vec![0; input.len()]);
        // As the app does it: from outside, with nothing but the number.
        let place = std::ptr::with_exposed_provenance_mut(place);
        unsafe { std::ptr::copy_nonoverlapping(input.as_ptr(), place, input.len()) };

        let answer = exchange.read(|files| Ok(Song::Kar(files.need("lrc")?.to_vec())));
        let bytes = exchange.bytes();
        assert_eq!(read_parts(&bytes).unwrap(), [("kar", &b"la la"[..])]);
        let place = bytes.as_ptr().addr() as u32;
        assert_eq!(split_answer(answer), (place, bytes.len() as u32));
    }
}
