//! Measures how long a plugin can take, to choose how many steps it gets. docs/plugins.md has the numbers.
//!
//! `cargo run --release -p qaraoke-plugins --example steps -- steps`, or `files` for how long a plugin takes to add.

use std::time::{Duration, Instant};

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
    match std::env::args().nth(1).as_deref() {
        Some("steps") => show_steps(),
        Some("files") => show_files(),
        _ => eprintln!("say what to measure: steps or files"),
    }
}

fn show_steps() {
    println!("A loop without an end, until its steps are used up");
    for (name, round) in ROUNDS {
        let body = format!(
            "(local $a i32) (local $l i64) (local $f f64) (loop $again {round} (br $again)) unreachable"
        );
        show(name, &plugin(&body), b"");
    }
    println!("\nA reader of a song of 4 MB");
    show("byte by byte", &plugin(READER), &vec![7; SONG]);
}

fn show_files() {
    println!("Files that are slow to translate, up to 16 MB");
    let body = |start: &[u8], repeated: &[u8], count, end: &[u8]| {
        [start, &repeated.repeat(count), end].concat()
    };
    // No locals, then `i32.const 1`, `i32.const 1` and `i32.add` again and again, `drop` and `end`.
    let adds = |count| body(b"\0\x41\x01", b"\x41\x01\x6a", count, b"\x1a\x0b");
    show_file("short functions", &body(b"\0", b"\x01", 38, b"\x0b"));
    show_file("middle functions", &adds(500));
    show_file("long functions", &adds(2_000_000));
    // 50,000 of one kind.
    let many_locals = body(b"\x01\xd0\x86\x03\x7e", b"\x01", 40, b"\x0b");
    show_file("many locals", &many_locals);
    // 50,000 of two kinds in turn.
    let mixed_locals = body(b"\xd0\x86\x03", b"\x01\x7f\x01\x7e", 25_000, b"\x0b");
    show_file("locals of two kinds", &mixed_locals);
    // `block` and its `end`.
    let blocks = [
        vec![0],
        b"\x02\x40".repeat(2_000_000),
        vec![0x0b; 2_000_001],
    ]
    .concat();
    show_file("blocks inside blocks", &blocks);
    // `i32.const 0` and a `br_table` to the end of the function, in a block.
    let branch = body(b"\x02\x40\x41\0\x0e\x90\x4e", b"\0", 10_001, b"\x0b");
    show_file("wide branches", &body(b"\0", &branch, 500, b"\x0b"));
}

/// Fills a file with copies of a function.
fn show_file(name: &str, body: &[u8]) {
    let counted = |bytes: &[u8]| [&number(bytes.len())[..], bytes].concat();
    let section = |kind: u8, content: &[u8]| [&[kind][..], &counted(content)].concat();
    let body = counted(body);
    let count = (16_000_000 / body.len()).clamp(1, 10_000);
    let file = [
        &b"\0asm\x01\0\0\0"[..],
        &section(0, &[&counted(b"qaraoke")[..], ABOUT.as_bytes()].concat()),
        // A function that takes and gives nothing, and all of them are of this kind.
        &section(1, b"\x01\x60\0\0"),
        &section(3, &[number(count), vec![0; count]].concat()),
        &section(10, &[number(count), body.repeat(count)].concat()),
    ]
    .concat();
    let start = Instant::now();
    let refusal = Plugin::new(&file).unwrap_err();
    let (took, size) = (start.elapsed(), file.len() as f64 / 1e6);
    println!("{name:26} {size:5.1} MB {took:8.0?}  {refusal:?}");
}

/// A length as WebAssembly writes it: 7 bits in each byte, the lowest first.
fn number(mut value: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    while value > 0x7f {
        bytes.push(value as u8 | 0x80);
        value >>= 7;
    }
    bytes.push(value as u8);
    bytes
}

fn plugin(read: &str) -> Plugin {
    let text = with_calls(&format!(
        "(table 1 funcref) (elem (i32.const 0) $nothing)
        (func $nothing)
        (func $locals (local {}))
        (func (export \"qaraoke_read\") (param $place i32) (param $length i32) (result i64) {read})",
        "i64 ".repeat(1000)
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
        let steps = plugin.read(&[("steps", song)]).steps;
        (start.elapsed(), steps)
    });
    let (took, steps): (Duration, u64) = tries.min().unwrap();
    let each = took.as_secs_f64() * 1e9 / steps as f64;
    println!("{name:26} {steps:11} steps {took:8.0?} {each:6.2} ns each");
}
