//! A plugin made for the tests and the examples, from text, so that nobody has to trust a binary.

/// The first byte of a file says what the plugin does with it, and the rest is what it does that with.
///
/// | `k` | gives the rest back as a `.kar`, after a look at each byte |
/// | `n` | gives the rest back as it is: the parts of an NCN song |
/// | `+` | gives the file beside it back as a `.kar` |
/// | `e` | says that it cannot read the file, with the rest as the reason |
/// | `l`, `m`, `b` | never ends, wants too much memory, gives back no song |
/// | anything else | stops |
const TEXT: &str = r#"(module
  (@custom "qaraoke" "ABOUT")
  (memory (export "memory") 2)
  (func (export "qaraoke_space") (param $length i32) (result i32)
    (local $more i32)
    (local.set $more (i32.sub
      (i32.shr_u (i32.add (local.get $length) (i32.const 131071)) (i32.const 16)) (memory.size)))
    (if (i32.gt_s (local.get $more) (i32.const 0)) (then (drop (memory.grow (local.get $more)))))
    (i32.const 65536))
  (func $answer (param $place i32) (param $length i32) (result i64)
    (i64.or (i64.shl (i64.extend_i32_u (local.get $place)) (i64.const 32))
      (i64.extend_i32_u (local.get $length))))
  (func $look (param $at i32) (param $end i32)
    (local $sum i32)
    (loop $next
      (if (i32.lt_u (local.get $at) (local.get $end)) (then
        (local.set $sum (i32.add (local.get $sum) (i32.load8_u (local.get $at))))
        (local.set $at (i32.add (local.get $at) (i32.const 1)))
        (br $next)))))
  ;; A part is one byte, the name of three letters, four bytes with the length, and the content.
  (func (export "qaraoke_read") (param $place i32) (param $length i32) (result i64)
    (local $kind i32) (local $size i32) (local $rest i32)
    (local.set $size (i32.sub (i32.load (i32.add (local.get $place) (i32.const 4))) (i32.const 1)))
    (local.set $kind (i32.load8_u (i32.add (local.get $place) (i32.const 8))))
    (local.set $rest (i32.add (local.get $place) (i32.const 9)))
    (if (i32.eq (local.get $kind) (i32.const 107)) (then ;; k
      (call $look (local.get $rest) (i32.add (local.get $rest) (local.get $size)))
      (i32.store (i32.sub (local.get $rest) (i32.const 8)) (i32.const 0x72616b03))
      (i32.store (i32.sub (local.get $rest) (i32.const 4)) (local.get $size))
      (return (call $answer (i32.sub (local.get $rest) (i32.const 8))
        (i32.add (local.get $size) (i32.const 8))))))
    (if (i32.eq (local.get $kind) (i32.const 110)) (then ;; n
      (return (call $answer (local.get $rest) (local.get $size)))))
    (if (i32.eq (local.get $kind) (i32.const 43)) (then ;; +
      (local.set $rest (i32.add (local.get $rest) (local.get $size)))
      (i32.store (local.get $rest) (i32.const 0x72616b03))
      (return (call $answer (local.get $rest)
        (i32.sub (i32.add (local.get $place) (local.get $length)) (local.get $rest))))))
    (if (i32.eq (local.get $kind) (i32.const 101)) (then ;; e
      (i32.store8 (i32.sub (local.get $rest) (i32.const 10)) (i32.const 5))
      (i32.store (i32.sub (local.get $rest) (i32.const 9)) (i32.const 0x6f727265))
      (i32.store8 (i32.sub (local.get $rest) (i32.const 5)) (i32.const 0x72))
      (i32.store (i32.sub (local.get $rest) (i32.const 4)) (local.get $size))
      (return (call $answer (i32.sub (local.get $rest) (i32.const 10))
        (i32.add (local.get $size) (i32.const 10))))))
    (if (i32.eq (local.get $kind) (i32.const 108)) (then (loop $on (br $on)))) ;; l
    (if (i32.eq (local.get $kind) (i32.const 109)) ;; m
      (then (drop (memory.grow (i32.const 2000)))))
    (if (i32.eq (local.get $kind) (i32.const 98)) ;; b
      (then (return (call $answer (local.get $place) (i32.const 3)))))
    unreachable))"#;

/// The file of a plugin for one ending of three letters, that wants the files with these endings too.
pub fn plugin(version: &str, opens: &str, with: &[&str]) -> Vec<u8> {
    named_plugin("Test", version, opens, with)
}

pub fn named_plugin(name: &str, version: &str, opens: &str, with: &[&str]) -> Vec<u8> {
    let with = with.iter().map(|ending| format!(r#""{ending}""#));
    let with = with.collect::<Vec<_>>().join(",");
    described_plugin(&format!(
        r#"{{"api":1,"name":"{name}","version":"{version}","by":"Us","page":"","opens":["{opens}"],"with":[{with}]}}"#
    ))
}

/// One that says this about itself, as JSON without a backslash.
pub fn described_plugin(about: &str) -> Vec<u8> {
    wat::parse_str(TEXT.replace("ABOUT", &about.replace('"', "\\\""))).expect("a plugin")
}
