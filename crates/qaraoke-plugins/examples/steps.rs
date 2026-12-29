//! Measures how long a plugin can take, to choose how many steps it gets. docs/plugins.md has the numbers.
//!
//! `cargo run --release -p qaraoke-plugins --example steps`

use std::{
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};

use qaraoke_plugins::Plugin;

const ABOUT: &str =
    r#"{"api":1,"name":"Steps","version":"1","by":"Us","page":"","opens":["steps"],"with":[]}"#;
/// As large as a `.kar` can be.
const SONG: usize = 4 * 1024 * 1024;

/// What each round of a loop without an end does.
const ROUNDS: [(&str, &str); 12] = [
    ("nothing", ""),
    ("adds", "(local.set $a (i32.add (i32.mul (local.get $a) (i32.const 5)) (i32.const 1)))"),
    ("loads from everywhere", "(local.set $a (i32.add (i32.load (i32.and (local.get $a) (i32.const 0x3fffff8)))
        (i32.add (i32.mul (local.get $a) (i32.const 0x19660d)) (i32.const 0x3c6ef35f))))"),
    ("stores to everywhere", "(local.set $a (i32.add (i32.mul (local.get $a) (i32.const 0x19660d)) (i32.const 0x3c6ef35f)))
        (i32.store (i32.and (local.get $a) (i32.const 0x3fffff8)) (local.get $a))"),
    ("divides", "(local.set $l (i64.div_u (i64.const -1) (i64.or (local.get $l) (i64.const 1))))"),
    ("roots", "(local.set $f (f64.sqrt (f64.add (local.get $f) (f64.const 1.5))))"),
    ("rounds a fraction", "(local.set $f (f64.nearest (f64.add (local.get $f) (f64.const 1.3))))"),
    ("calls", "(call $nothing)"),
    ("calls through the table", "(call_indirect (i32.const 0))"),
    ("calls with many locals", "(call $locals)"),
    ("copies 64 bytes", "(memory.copy (i32.const 64) (i32.const 0) (i32.const 64))"),
    ("copies 16 MB", "(memory.copy (i32.const 0x1000000) (i32.const 0) (i32.const 0x1000000))"),
];

/// Makes one chain through all of the 64 MB, with a place in every 64 bytes, each far from the one before. Whoever follows
/// it waits for the memory at each step, and that is the slowest a plugin can do.
const CHAIN: &str = "(loop $fill
      (i32.store (local.get $a) (i32.and (i32.add (i32.mul (local.get $a) (i32.const 0x19660d))
        (i32.const 0x3c6ef340)) (i32.const 0x3ffffc0)))
      (br_if $fill (i32.lt_u (local.tee $a (i32.add (local.get $a) (i32.const 64))) (i32.const 0x4000000))))
    (local.set $a (i32.const 0))";

/// Takes a song apart and puts it together again, one byte at a time: changes each byte with a key, looks it up in a
/// table for a checksum, writes it somewhere else, and copies all of it once more.
const READER: &str = "(local $n i32) (local $sum i32) (local $byte i32)
    (loop $again
      (local.set $byte (i32.xor (i32.load8_u (i32.add (local.get $place) (local.get $n)))
        (i32.and (local.get $n) (i32.const 0xff))))
      (local.set $sum (i32.xor (i32.shr_u (local.get $sum) (i32.const 8))
        (i32.load (i32.add (i32.const 0x1800000)
          (i32.shl (i32.and (i32.xor (local.get $sum) (local.get $byte)) (i32.const 0xff)) (i32.const 2))))))
      (i32.store8 (i32.add (i32.const 0x1000000) (local.get $n)) (local.get $byte))
      (br_if $again (i32.lt_u (local.tee $n (i32.add (local.get $n) (i32.const 1))) (local.get $length))))
    (memory.copy (i32.const 0x2000000) (i32.const 0x1000000) (local.get $length))
    (i64.extend_i32_u (i32.and (local.get $sum) (i32.const 0)))";

fn main() {
    println!("A loop without an end, until its steps are used up");
    for (name, round) in ROUNDS {
        show(name, &endless("", round), b"");
    }
    let follow = "(i32.load ".repeat(32);
    let round = format!("(local.set $a {follow} (local.get $a) {})", ")".repeat(32));
    show("follows a chain", &endless(CHAIN, &round), b"");
    println!("\nA reader of a song of 4 MB");
    show("byte by byte", &plugin(READER), &vec![7; SONG]);
}

fn endless(first: &str, round: &str) -> Plugin {
    plugin(&format!(
        "(local $a i32) (local $l i64) (local $f f64) {first} (loop $again {round} (br $again)) unreachable"
    ))
}

fn plugin(read: &str) -> Plugin {
    let text = with_calls(&format!(
        "(table 1 funcref) (elem (i32.const 0) $nothing)
        (func $nothing)
        (func $locals (local {}))
        (func (export \"qaraoke_read\") (param $place i32) (param $length i32) (result i64) {read})",
        "i64 ".repeat(29_000)
    ));
    Plugin::new(&wat::parse_str(text).unwrap()).unwrap()
}

fn with_calls(more: &str) -> String {
    let about = ABOUT.replace('"', "\\\"");
    format!(
        "(module (@custom \"qaraoke\" \"{about}\") (memory (export \"memory\") 1024)
        (func (export \"qaraoke_space\") (param i32) (result i32) i32.const 0) {more})"
    )
}

fn show(name: &str, plugin: &Plugin, song: &[u8]) {
    // The better of two: the other one had to share the computer.
    let tries = (0..2).map(|_| {
        let start = Instant::now();
        let steps = plugin
            .read(&[("steps", song)], &AtomicBool::new(false))
            .steps;
        (start.elapsed(), steps)
    });
    let (took, steps): (Duration, u64) = tries.min().unwrap();
    let each = took.as_secs_f64() * 1e9 / steps as f64;
    println!("{name:26} {steps:11} steps {took:8.0?} {each:6.2} ns each");
}
