//! Broken plugins and answers made at random. An error is fine, a panic or a hang is not.

use std::{
    panic::catch_unwind,
    time::{Duration, Instant},
};

use fastrand::Rng;

use crate::{
    Failure, Plugin,
    api::write_parts,
    test_plugins::{MEMORY, SPACE, WANTED, answering, read_call, text_with, wasm},
};

const TIME: Duration = Duration::from_secs(2);
/// Fewer than the app allows, so that there is time for many cases.
const STEPS: u64 = 1_000_000;

/// Gives how many cases there were, and how many of them went well.
pub(crate) fn run(case: fn(Rng) -> bool) -> (u64, u64) {
    let start = Instant::now();
    let (mut cases, mut good) = (0, 0);
    while start.elapsed() < TIME {
        // Each case depends on its number only, so that a failure can be repeated.
        let result = catch_unwind(|| case(Rng::with_seed(cases)));
        good += u64::from(result.unwrap_or_else(|_| panic!("case {cases} failed")));
        cases += 1;
    }
    (cases, good)
}

#[test]
fn random_plugins_never_panic() {
    let (cases, good) = run(random_plugin);
    // Most of the changes are small, so that some plugins still run.
    assert!(good > cases / 20, "only {good} plugins in {cases} cases");
}

/// A fast computer came to this case, where `wasmi` failed a check that only a debug build has.
#[test]
fn a_plugin_with_too_many_ends_is_refused() {
    random_plugin(Rng::with_seed(23_622));
}

fn random_plugin(mut random: Rng) -> bool {
    let body = "(local $n i32)
            (loop $again
              (i32.store8 (local.get $n) (i32.load8_u (i32.add (local.get $place) (local.get $n))))
              (local.set $n (i32.add (local.get $n) (i32.const 1)))
              (br_if $again (i32.lt_u (local.get $n) (local.get $length))))
            (drop (memory.grow (i32.const 1)))
            (i64.extend_i32_u (local.get $length))";
    let table = "(table 4 funcref) (elem (i32.const 0) $read)";
    let mut file = wasm(&text_with(&[MEMORY, SPACE, table, &read_call(body)]));
    damage(&mut file, &mut random);
    let plugin = Plugin::new(&file);
    plugin.is_ok_and(|plugin| {
        let reading = plugin.read_within(STEPS, &[("lrc", b"words")], &WANTED);
        assert!(reading.steps <= STEPS);
        true
    })
}

#[test]
fn random_files_are_no_plugins() {
    let (_, good) = run(|mut random| {
        let mut file = b"\0asm\x01\0\0\0".to_vec();
        file.extend(std::iter::repeat_with(|| random.u8(..)).take(1000));
        let whole = Plugin::new(&file).is_ok();
        whole || Plugin::new(&file[8..]).is_ok()
    });
    assert_eq!(good, 0);
}

#[test]
fn random_answers_never_panic() {
    let (cases, good) = run(|mut random| {
        let answers = [&["kar"][..], &["mid", "lyr", "cur"], &["error"]];
        let names = random.choice(answers).unwrap().iter();
        let parts: Vec<_> = names.map(|name| (*name, &b"content"[..])).collect();
        let mut answer = write_parts(&parts).unwrap();
        damage(&mut answer, &mut random);
        let result = answering(&answer).read_within(STEPS, &[], &WANTED).result;
        let expected = |failure| matches!(failure, Failure::WrongParts | Failure::Refused(_));
        result.map_err(|failure| assert!(expected(failure))).is_ok()
    });
    assert!(good > cases / 20, "only {good} songs in {cases} cases");
}

pub(crate) fn damage(bytes: &mut Vec<u8>, random: &mut Rng) {
    for _ in 0..random.usize(..3) {
        let at = random.usize(..=bytes.len());
        match random.u8(..8) {
            0 => bytes.truncate(at),
            1 => bytes.insert(at, random.u8(..)),
            _ => {
                if let Some(byte) = bytes.get_mut(at) {
                    *byte = random.u8(..);
                }
            }
        }
    }
}
