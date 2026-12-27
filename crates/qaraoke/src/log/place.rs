//! A place in the code, and the short code for it.

use std::{fmt, panic::Location};

/// It is written from the name of the crate. The folders of the computer that built the app stay out.
pub struct Place<'a> {
    file: &'a str,
    line: u32,
    column: u32,
}

impl<'a> Place<'a> {
    pub fn new(location: &'a Location<'a>) -> Self {
        Self {
            file: from_crate(location.file()),
            line: location.line(),
            column: location.column(),
        }
    }
}

impl fmt::Display for Place<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The same on every system, because the code is made from it.
        let file = self.file.replace('\\', "/");
        write!(f, "{file}:{}:{}", self.line, self.column)
    }
}

const SEPARATORS: [char; 2] = ['/', '\\'];

/// The part of a path that starts with the name of the crate. Of a path that is not known, only the
/// name of the file is left.
fn from_crate(path: &str) -> &str {
    let rest = after(path, ["registry", "src"], 1)
        .or_else(|| after(path, ["git", "checkouts"], 2))
        // The standard library, as its makers built it and with its source on the computer.
        .or_else(|| after(path, ["", "rustc"], 2))
        .or_else(|| after(path, ["rust", "library"], 0))
        .or_else(|| after(path, ["rust", "deps"], 0))
        .or_else(|| is_relative(path).then_some(path));
    match rest {
        Some(rest) => {
            let rest = without_folder(rest, ".");
            without_folder(rest, "crates")
        }
        None => path.rsplit(SEPARATORS).next().unwrap_or_default(),
    }
}

/// What comes after two folders that follow each other, and after some more.
fn after<'a>(path: &'a str, folders: [&str; 2], more: usize) -> Option<&'a str> {
    let mut rest = path;
    while let Some((folder, next)) = rest.split_once(SEPARATORS) {
        if folder == folders[0]
            && let Some((second, end)) = next.split_once(SEPARATORS)
            && second == folders[1]
        {
            return (0..more).try_fold(end, |end, _| Some(end.split_once(SEPARATORS)?.1));
        }
        rest = next;
    }
    None
}

/// Cargo gives the files of this workspace like this.
fn is_relative(path: &str) -> bool {
    !path.starts_with(SEPARATORS) && !path.contains(':')
}

fn without_folder<'a>(path: &'a str, folder: &str) -> &'a str {
    match path.split_once(SEPARATORS) {
        Some((first, rest)) if first == folder => rest,
        _ => path,
    }
}

/// The same for the same place in the same version. It does not use the hasher of the standard library,
/// which may give something else after an update of Rust.
pub fn problem_code(version: &str, place: &Place) -> String {
    // FNV-1a.
    let hash = format!("{version}\n{place}")
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    let short = (0..4).fold(0, |short, part| short ^ (hash >> (16 * part)) & 0xFFFF);
    format!("QK-{short:04X}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_starts_with_its_crate() {
        let paths = [
            ("crates/qaraoke/src/main.rs", "qaraoke/src/main.rs"),
            (r"crates\qaraoke\src\main.rs", r"qaraoke\src\main.rs"),
            ("./crates/qaraoke/src/main.rs", "qaraoke/src/main.rs"),
            (
                "crates/qaraoke-library/tests/library/scan.rs",
                "qaraoke-library/tests/library/scan.rs",
            ),
            (
                "/Users/malee/.cargo/registry/src/index.crates.io-1949/rustysynth-1.3.8/src/voice.rs",
                "rustysynth-1.3.8/src/voice.rs",
            ),
            (
                r"C:\Users\malee\.cargo\registry\src\index.crates.io-1949\midly-0.5.3\src\smf.rs",
                r"midly-0.5.3\src\smf.rs",
            ),
            (
                "cargo/registry/src/index.crates.io-1949/rustysynth-1.3.8/src/voice.rs",
                "rustysynth-1.3.8/src/voice.rs",
            ),
            (
                "/Users/malee/.cargo/git/checkouts/gpui-1c75/9b5c8f9/crates/gpui/src/app.rs",
                "gpui/src/app.rs",
            ),
            (
                "/rustc/0ef1bc386059/library/core/src/option.rs",
                "core/src/option.rs",
            ),
            (
                r"/rustc/0ef1bc386059\library\core\src\option.rs",
                r"core\src\option.rs",
            ),
            (
                "rust/lib/rustlib/src/rust/library/core/src/option.rs",
                "core/src/option.rs",
            ),
            (
                "/rust/deps/hashbrown-0.17.0/src/raw.rs",
                "hashbrown-0.17.0/src/raw.rs",
            ),
        ];
        for (path, place) in paths {
            assert_eq!(from_crate(path), place, "{path}");
        }
    }

    #[test]
    fn an_unknown_folder_is_left_out() {
        for path in [
            "/Users/malee/code/target/debug/build/gpui-12/out/scene.rs",
            r"C:\code\malee\scene.rs",
            r"\\malee\code\scene.rs",
            "/Users/malee/registry/scene.rs",
            "/home/malee/git/checkouts/scene.rs",
            "scene.rs",
        ] {
            assert_eq!(from_crate(path), "scene.rs", "{path}");
        }
    }

    #[test]
    fn the_same_place_in_the_same_version_has_the_same_code() {
        let code = |version, file, line, column| {
            let file = from_crate(file);
            problem_code(version, &Place { file, line, column })
        };
        let first = code("0.1.0", "crates/qaraoke/src/main.rs", 12, 5);
        // Written down, so that a change of the way it is made does not go unseen.
        assert_eq!(first, "QK-D336");
        assert_eq!(first, code("0.1.0", r"crates\qaraoke\src\main.rs", 12, 5));
        assert_eq!(first, code("0.1.0", "./crates/qaraoke/src/main.rs", 12, 5));
        assert_ne!(first, code("0.1.1", "crates/qaraoke/src/main.rs", 12, 5));
        assert_ne!(first, code("0.1.0", "crates/qaraoke/src/host.rs", 12, 5));
        assert_ne!(first, code("0.1.0", "crates/qaraoke/src/main.rs", 13, 5));
        assert_ne!(first, code("0.1.0", "crates/qaraoke/src/main.rs", 12, 6));
    }
}
