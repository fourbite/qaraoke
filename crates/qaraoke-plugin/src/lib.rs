//! The kit for plugins that read other kinds of song files. docs/plugins.md leads from an empty folder to one that reads a
//! song.
//!
//! A plugin says what it is with [`reader!`], and has one function that turns the files of a song into a [`Song`].
//! Most make a `.kar` with [`NewKar`], from music that is there and words with times.
//!
//! The kit is under Apache-2.0. A plugin made with it can have any license.

mod about;
// The other side of the calls uses the same file, so both always agree. That side has uses for all of it.
#[allow(dead_code)]
#[path = "../../qaraoke-plugins/src/api.rs"]
mod api;
mod call;
mod files;
#[cfg(test)]
mod page_tests;

pub use about::About;
pub use call::Exchange;
pub use files::{Files, Reason, Song};
pub use qaraoke_song::{Language, LyricLine, MidiError, NewKar, Problem, read_text};

/// Says what the plugin is, and makes everything that Qaraoke looks for in its file.
///
/// ```
/// use qaraoke_plugin::{Files, Reason, Song};
///
/// qaraoke_plugin::reader! {
///     name: "My reader",
///     version: "1",
///     by: "Somebody",
///     page: "https://example.com",
///     opens: ["song"],
///     with: ["mid"],
///     read: read,
/// }
///
/// fn read(files: &Files) -> Result<Song, Reason> {
///     Ok(Song::Kar(files.need("song")?.to_vec()))
/// }
/// # fn main() {}
/// ```
///
/// `opens` has the endings that it reads, and `with` those of the files with the same name that it needs too.
///
/// A plugin can have `#![deny(unsafe_code)]`. With `forbid` it does not compile, because the names of the calls have to be
/// marked as unsafe.
#[macro_export]
macro_rules! reader {
    (
        name: $name:expr,
        version: $version:expr,
        by: $by:expr,
        page: $page:expr,
        opens: $opens:expr,
        with: $with:expr,
        read: $read:expr $(,)?
    ) => {
        const _: () = {
            const ABOUT: $crate::About = $crate::About {
                name: $name,
                version: $version,
                by: $by,
                page: $page,
                opens: &$opens,
                with: &$with,
            };
            // Here too, so that a mistake is found where the tests of the plugin run, and not only in WebAssembly.
            const LENGTH: usize = ABOUT.length();
            const READ: fn(&$crate::Files) -> ::core::result::Result<$crate::Song, $crate::Reason> =
                $read;

            // Only WebAssembly has sections and calls like these.
            #[cfg(target_arch = "wasm32")]
            #[allow(unsafe_code)]
            const _: () = {
                #[used]
                #[unsafe(link_section = "qaraoke")]
                static SECTION: [u8; LENGTH] = ABOUT.section();

                static EXCHANGE: $crate::Exchange = $crate::Exchange::new();

                #[unsafe(no_mangle)]
                extern "C" fn qaraoke_space(length: usize) -> usize {
                    EXCHANGE.space(length)
                }

                #[unsafe(no_mangle)]
                extern "C" fn qaraoke_read(_: usize, _: usize) -> u64 {
                    EXCHANGE.read(READ)
                }
            };

            // Anywhere else nothing calls the reader, and the compiler would say so.
            let _ = (LENGTH, READ);
        };
    };
}
