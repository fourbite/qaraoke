//! Plugins made for the tests, from text, so that nobody has to trust a binary.

use std::sync::atomic::AtomicBool;

use crate::Plugin;

/// Nobody cancels these.
pub static WANTED: AtomicBool = AtomicBool::new(false);

pub const ABOUT: &str = r#"{"api": 1, "name": "Test", "version": "1", "by": "Us", "page": "",
    "opens": ["lrc"], "with": ["mid"]}"#;

/// Room for a file from 64 KB on, in a memory of 128 KB.
pub const MEMORY: &str = r#"(memory (export "memory") 2)"#;
pub const SPACE: &str =
    r#"(func (export "qaraoke_space") (param i32) (result i32) i32.const 65536)"#;

pub fn wasm(text: &str) -> Vec<u8> {
    wat::parse_str(text).unwrap_or_else(|error| panic!("{error}"))
}

/// The bytes of a text in the text of a plugin.
pub fn quoted(bytes: &[u8]) -> String {
    let escaped = bytes.iter().map(|byte| format!("\\{byte:02x}"));
    format!("\"{}\"", escaped.collect::<String>())
}

pub fn section(about: &str) -> String {
    format!("(@custom \"qaraoke\" {})", quoted(about.as_bytes()))
}

/// The call that reads, with this inside. `$place` and `$length` are where the file is.
pub fn read_call(body: &str) -> String {
    format!(
        r#"(func $read (export "qaraoke_read") (param $place i32) (param $length i32) (result i64) {body})"#
    )
}

pub fn text_with(parts: &[&str]) -> String {
    format!("(module {} {})", section(ABOUT), parts.join("\n"))
}

pub fn plugin_with(parts: &[&str]) -> Plugin {
    Plugin::new(&wasm(&text_with(parts))).unwrap()
}

/// A plugin that is right but for what it does with a file.
pub fn reader(body: &str) -> Plugin {
    plugin_with(&[MEMORY, SPACE, &read_call(body)])
}

/// A plugin that always gives this answer.
pub fn answering(answer: &[u8]) -> Plugin {
    let data = format!("(data (i32.const 0) {})", quoted(answer));
    let memory = format!(
        r#"(memory (export "memory") {})"#,
        answer.len().div_ceil(65536) + 2
    );
    // The file goes behind the answer.
    let space = format!(
        r#"(func (export "qaraoke_space") (param i32) (result i32) i32.const {})"#,
        answer.len()
    );
    let read = read_call(&format!("i64.const {}", answer.len()));
    plugin_with(&[&memory, &data, &space, &read])
}
