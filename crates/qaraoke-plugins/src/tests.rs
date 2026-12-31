use std::{
    fs::{self, File},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use crate::{
    Failure, Files, Part, Plugin, Reading, Refusal,
    api::write_parts,
    test_plugins::{
        ABOUT, MEMORY, SPACE, WANTED, answering, plugin_with, read_call, reader, section,
        text_with, wasm,
    },
};

/// Memory comes in pages.
const PAGE: usize = 64 * 1024;
const FILE: &[Part] = &[("lrc", b"[00:01.00]la"), ("mid", b"MThd")];

fn read(plugin: &Plugin) -> Result<Files, Failure> {
    plugin.read(FILE, &WANTED).result
}

fn refused(text: &str) -> Refusal {
    Plugin::new(&wasm(text)).unwrap_err()
}

fn kar(content: &[u8]) -> Result<Files, Failure> {
    Ok(Files::Kar(content.to_vec()))
}

/// A plugin that is right, and gives back all that it was given as a `.kar`.
fn echo() -> Plugin {
    reader(
        "(i32.store (i32.const 0) (i32.const 0x72616b03)) ;; 3, k, a, r
         (i32.store (i32.const 4) (local.get $length))
         (memory.copy (i32.const 8) (local.get $place) (local.get $length))
         (i64.extend_i32_u (i32.add (local.get $length) (i32.const 8)))",
    )
}

// Adding one

#[test]
fn a_plugin_says_what_it_is() {
    let plugin = echo();
    let about = plugin.about();
    assert_eq!((&*about.name, &*about.by), ("Test", "Us"));
    assert_eq!(
        (&about.opens[..], &about.with[..]),
        (&["lrc".to_owned()][..], &["mid".to_owned()][..])
    );
}

#[test]
fn a_file_over_16_mb_is_refused() {
    let mut file = wasm(&text_with(&[MEMORY, SPACE, &read_call("i64.const 0")]));
    // A custom section that fills the file. Its length and the length of its name take 5 bytes here.
    let left = 16 * 1024 * 1024 - file.len() - 5;
    file.push(0);
    file.extend((0..4).map(|n| (left >> (7 * n)) as u8 & 0x7F | if n < 3 { 0x80 } else { 0 }));
    file.resize(16 * 1024 * 1024, 0);
    assert!(Plugin::new(&file).is_ok());
    file.push(0);
    assert_eq!(Plugin::new(&file).unwrap_err(), Refusal::TooLarge);
}

#[test]
fn a_file_is_read_as_far_as_a_plugin_can_be_long() {
    let folder = std::env::temp_dir();
    // Anything can lie where our copy was.
    assert!(Plugin::read_file(&folder).is_err());
    let path = folder.join(format!("qaraoke-long-plugin-{}", std::process::id()));
    fs::write(&path, b"\0asm").unwrap();
    let small = Plugin::read_file(&path);
    let file = File::options().write(true).open(&path).unwrap();
    file.set_len(20 * 1024 * 1024).unwrap();
    let large = Plugin::read_file(&path).unwrap();
    fs::remove_file(&path).unwrap();
    assert_eq!(small.unwrap(), b"\0asm");
    assert_eq!(large.len(), 16 * 1024 * 1024 + 1);
    assert_eq!(Plugin::new(&large).unwrap_err(), Refusal::TooLarge);
}

#[test]
fn what_is_not_webassembly_is_refused() {
    let good = wasm(&text_with(&[MEMORY, SPACE, &read_call("i64.const 0")]));
    let text = text_with(&[MEMORY, SPACE, &read_call("i64.const 0")]);
    for file in [&b""[..], b"MThd", &good[..good.len() - 1], text.as_bytes()] {
        assert_eq!(Plugin::new(file).unwrap_err(), Refusal::NotWebAssembly);
    }
}

#[test]
fn a_file_without_a_section_or_with_a_broken_one_is_refused() {
    let read = read_call("i64.const 0");
    let module = |section: &str| format!("(module {section} {MEMORY} {SPACE} {read})");
    assert_eq!(refused(&module("")), Refusal::NoSection);
    let other = module(r#"(@custom "other" "{}")"#);
    assert_eq!(refused(&other), Refusal::NoSection);
    assert_eq!(refused(&module(&section("{"))), Refusal::BadSection);
    let next = ABOUT.replace("1,", "2,");
    assert_eq!(refused(&module(&section(&next))), Refusal::OtherApi(2));
    // A later API may allow what this one refuses, and may have what nobody knows yet.
    let mut later = wasm(&format!("(module {})", section(&next)));
    later.extend(b"\x63\x01\0");
    assert_eq!(Plugin::new(&later).unwrap_err(), Refusal::OtherApi(2));
    let ours = ABOUT.replace("lrc", "kar");
    let opens_ours = Refusal::OpensOurs("kar".into());
    assert_eq!(refused(&module(&section(&ours))), opens_ours);
}

#[test]
fn a_file_that_imports_something_is_refused() {
    for what in ["(func)", "(memory 1)", "(global i32)", "(table 1 funcref)"] {
        let import = format!(r#"(import "env" "thing" {what})"#);
        let space = SPACE.replace("i32.const 65536", "i32.const 0");
        // Only one memory is allowed, so this one has none of its own.
        let memory = if what.contains("memory") { "" } else { MEMORY };
        let text = text_with(&[&import, memory, &space, &read_call("i64.const 0")]);
        assert_eq!(refused(&text), Refusal::Imports, "{what}");
    }
}

#[test]
fn a_file_without_one_of_the_calls_is_refused() {
    let read = read_call("i64.const 0");
    let missing = |parts: &[&str]| refused(&text_with(parts));
    assert_eq!(missing(&[SPACE, &read]), Refusal::Missing("memory"));
    let hidden = missing(&["(memory 2)", SPACE, &read]);
    assert_eq!(hidden, Refusal::Missing("memory"));
    let no_space = Refusal::Missing("qaraoke_space");
    assert_eq!(missing(&[MEMORY, &read]), no_space);
    let no_read = Refusal::Missing("qaraoke_read");
    assert_eq!(missing(&[MEMORY, SPACE]), no_read);

    // Under the right name, but of another kind.
    let global = r#"(global (export "qaraoke_space") i32 (i32.const 0))"#;
    assert_eq!(missing(&[MEMORY, global, &read]), no_space);
    let takes_more = SPACE.replace("(param i32)", "(param i32 i32)");
    assert_eq!(missing(&[MEMORY, &takes_more, &read]), no_space);
    let gives_less = r#"(func (export "qaraoke_read") (param i32 i32) (result i32) i32.const 0)"#;
    assert_eq!(missing(&[MEMORY, SPACE, gives_less]), no_read);
}

#[test]
fn a_file_that_cannot_run_in_the_box_is_refused() {
    let read = read_call("i64.const 0");
    let start = "(func $start) (start $start)";
    let text = text_with(&[MEMORY, SPACE, &read, start]);
    assert_eq!(refused(&text), Refusal::Unsupported);
    let globals = "(global i32 (i32.const 0))".repeat(1001);
    let text = text_with(&[MEMORY, SPACE, &read, &globals]);
    assert_eq!(refused(&text), Refusal::Unsupported);
    let memories = text_with(&[MEMORY, "(memory 1)", SPACE, &read]);
    assert_eq!(refused(&memories), Refusal::Unsupported);
}

#[test]
fn a_file_with_what_wasmi_does_not_know_is_unsupported() {
    // Good WebAssembly, so its author has to hear something else than that it is none.
    for body in [
        "(drop (v128.const i64x2 0 0)) i64.const 0",
        "(block $end (try_table (catch_all $end))) i64.const 0",
        "(block (result i32 i32) i32.const 0 i32.const 0) drop drop i64.const 0",
    ] {
        let text = text_with(&[MEMORY, SPACE, &read_call(body)]);
        assert_eq!(refused(&text), Refusal::Unsupported, "{body}");
    }
    let large = text_with(&[
        r#"(memory (export "memory") i64 2)"#,
        SPACE,
        &read_call("i64.const 0"),
    ]);
    assert_eq!(refused(&large), Refusal::Unsupported);
    // A section of a kind that nobody knows yet.
    let mut next = wasm(&text_with(&[MEMORY, SPACE, &read_call("i64.const 0")]));
    next.extend(b"\x63\x01\0");
    assert_eq!(Plugin::new(&next).unwrap_err(), Refusal::Unsupported);
}

#[test]
fn a_file_that_wants_too_much_from_the_start_is_refused() {
    let read = read_call("i64.const 0");
    let start = |parts: &[&str]| {
        Plugin::new(&wasm(&text_with(&[parts, &[SPACE, &read]].concat()))).map(|_| ())
    };
    let memory = |pages: u32| format!(r#"(memory (export "memory") {pages})"#);
    assert_eq!(start(&[&memory(1024)]), Ok(()));
    assert_eq!(start(&[&memory(1025)]), Err(Refusal::CannotStart));
    assert_eq!(start(&[MEMORY, "(table 100000 funcref)"]), Ok(()));
    let table = start(&[MEMORY, "(table 100001 funcref)"]);
    assert_eq!(table, Err(Refusal::CannotStart));
    let tables = start(&[MEMORY, "(table 1 funcref) (table 1 funcref)"]);
    assert_eq!(tables, Err(Refusal::CannotStart));
    let data = start(&[MEMORY, r#"(data (i32.const 131071) "ab")"#]);
    assert_eq!(data, Err(Refusal::CannotStart));
}

// Reading

#[test]
fn a_plugin_gets_the_parts_and_gives_back_a_song() {
    assert_eq!(read(&echo()), kar(&write_parts(FILE).unwrap()));
}

#[test]
fn an_ncn_song_comes_back_in_every_order() {
    let mut parts: [Part; 3] = [("cur", b"times"), ("lyr", b"words"), ("mid", b"music")];
    let ncn = Ok(Files::Ncn {
        mid: b"music".into(),
        lyr: b"words".into(),
        cur: b"times".into(),
    });
    for _ in 0..3 {
        parts.rotate_left(1);
        assert_eq!(read(&answering(&write_parts(&parts).unwrap())), ncn);
    }
}

#[test]
fn a_plugin_can_say_why_it_does_not_read_a_file() {
    let reason = |text: &str| {
        read(&answering(
            &write_parts(&[("error", text.as_bytes())]).unwrap(),
        ))
    };
    let refused = |text: &str| Err(Failure::Refused(text.into()));
    assert_eq!(reason("เพลงนี้ไม่มีเวลา"), refused("เพลงนี้ไม่มีเวลา"));
    assert_eq!(reason(&"ก".repeat(201)), refused(&"ก".repeat(200)));
}

#[test]
fn parts_that_do_not_fit_are_an_error() {
    let answers: [&[Part]; 7] = [
        &[],
        &[("mp3", b"1")],
        &[("KAR", b"1")],
        &[("kar", b"1"), ("kar", b"2")],
        &[("mid", b"1"), ("lyr", b"2")],
        &[("mid", b"1"), ("lyr", b"2"), ("cur", b"3"), ("kar", b"4")],
        &[("error", b"\xff")],
    ];
    for answer in answers {
        let result = read(&answering(&write_parts(answer).unwrap()));
        assert_eq!(result, Err(Failure::WrongParts), "{answer:?}");
    }
    assert_eq!(read(&answering(b"\x03ka")), Err(Failure::WrongParts));
}

#[test]
fn an_answer_has_up_to_5_mb() {
    // The name and the lengths take 8 bytes.
    let mut content = vec![b'a'; 5 * 1024 * 1024 - 8];
    let answer = |content: &[u8]| read(&answering(&write_parts(&[("kar", content)]).unwrap()));
    assert_eq!(answer(&content), kar(&content));
    content.push(b'a');
    assert_eq!(answer(&content), Err(Failure::TooLong));
}

#[test]
fn an_answer_outside_of_the_memory_is_an_error() {
    let answer = |place: u32, length: u32| {
        let answer = u64::from(place) << 32 | u64::from(length);
        read(&reader(&format!("i64.const {answer}")))
    };
    // Nothing at the very end is inside, but it is no song.
    assert_eq!(answer(131_072, 0), Err(Failure::WrongParts));
    for (place, length) in [
        (131_072, 1),
        (131_073, 0),
        (0, 131_073),
        (u32::MAX, u32::MAX),
    ] {
        let result = answer(place, length);
        assert_eq!(result, Err(Failure::OutsideMemory), "{place} {length}");
    }
}

#[test]
fn a_place_for_the_file_outside_of_the_memory_is_an_error() {
    for place in ["131071", "-1"] {
        let space = SPACE.replace("65536", place);
        let plugin = plugin_with(&[MEMORY, &space, &read_call("i64.const 0")]);
        assert_eq!(read(&plugin), Err(Failure::OutsideMemory));
    }
}

#[test]
fn a_loop_without_an_end_is_stopped() {
    let endless = "(loop $again (br $again)) unreachable";
    let reading = reader(endless).read(FILE, &WANTED);
    assert_eq!(reading.result, Err(Failure::TooManySteps));
    // In the other call too.
    let space = SPACE.replace("i32.const 65536", endless);
    let plugin = plugin_with(&[MEMORY, &space, &read_call("i64.const 0")]);
    assert_eq!(read(&plugin), Err(Failure::TooManySteps));
}

#[test]
fn a_plugin_is_stopped_when_nobody_wants_its_answer() {
    let plugin = Arc::new(reader("(loop $again (br $again)) unreachable"));
    let cancelled = Arc::new(AtomicBool::new(false));
    let reading = std::thread::spawn({
        let (plugin, cancelled) = (plugin.clone(), cancelled.clone());
        // It would take years.
        move || plugin.read_within(u64::MAX, FILE, &cancelled)
    });
    cancelled.store(true, Ordering::Relaxed);
    assert_eq!(reading.join().unwrap().result, Err(Failure::Cancelled));
    // Also before it starts.
    let expected = Reading {
        result: Err(Failure::Cancelled),
        steps: 0,
        memory: 2 * PAGE,
    };
    assert_eq!(plugin.read(FILE, &cancelled), expected);
}

#[test]
fn steps_that_run_out_while_something_grows_are_the_reason() {
    let table = "(table 1 funcref)";
    for grow in [
        "(drop (memory.grow (i32.const 1022)))",
        "(drop (table.grow (ref.null func) (i32.const 99999)))",
    ] {
        let plugin = plugin_with(&[
            MEMORY,
            table,
            SPACE,
            &read_call(&format!("{grow} i64.const 0")),
        ]);
        let steps = plugin.read(FILE, &WANTED).steps;
        assert!(steps > 1000, "{grow} took {steps}");
        let stopped = plugin.read_within(steps - 1, FILE, &WANTED);
        assert_eq!(stopped.result, Err(Failure::TooManySteps), "{grow}");
        let whole = plugin.read_within(steps, FILE, &WANTED);
        assert_eq!(whole.result, Err(Failure::WrongParts), "{grow}");
    }
}

#[test]
fn many_steps_never_fill_the_stack() {
    // Some interpreters go to the next step with a call. Then one of these ends the whole process.
    let table = "(table 1 funcref) (elem (i32.const 0) $nothing) (func $nothing)";
    for step in [
        "",
        "(call $nothing)",
        "(call_indirect (i32.const 0))",
        "(drop (memory.grow (i32.const 0)))",
    ] {
        let body = format!("(loop $again {step} (br $again)) unreachable");
        let plugin = plugin_with(&[MEMORY, SPACE, table, &read_call(&body)]);
        let result = plugin.read_within(10_000_000, FILE, &WANTED).result;
        assert_eq!(result, Err(Failure::TooManySteps), "{step}");
    }
}

#[test]
fn both_calls_share_their_steps() {
    let count = "(local $n i32) (local.set $n (i32.const 1000))
        (loop $again (br_if $again (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))";
    let space = SPACE.replace("i32.const 65536", &format!("{count} i32.const 65536"));
    let read = read_call(&format!("{count} i64.const 0"));
    let plugin = plugin_with(&[MEMORY, &space, &read]);
    let steps = plugin.read(FILE, &WANTED).steps;
    assert_eq!(
        plugin.read_within(steps, FILE, &WANTED).result,
        Err(Failure::WrongParts)
    );
    let stopped = plugin.read_within(steps - 1, FILE, &WANTED);
    assert_eq!(stopped.result, Err(Failure::TooManySteps));
    assert!(stopped.steps < steps);
}

#[test]
fn memory_grows_up_to_64_mb() {
    let grow = |pages: u32| {
        let grow = format!("(drop (memory.grow (i32.const {pages}))) (i64.const 0)");
        read(&reader(&grow))
    };
    // It has two pages already.
    assert_eq!(grow(1022), Err(Failure::WrongParts));
    assert_eq!(grow(1023), Err(Failure::TooMuchMemory));
    let forever = "(loop $again (drop (memory.grow (i32.const 1))) (br $again)) unreachable";
    assert_eq!(read(&reader(forever)), Err(Failure::TooMuchMemory));
}

#[test]
fn the_table_of_calls_grows_up_to_a_limit() {
    let grow = |more: u32| {
        let grow = format!("(drop (table.grow (ref.null func) (i32.const {more}))) i64.const 0");
        let table = "(table 1 funcref)";
        read(&plugin_with(&[MEMORY, table, SPACE, &read_call(&grow)]))
    };
    assert_eq!(grow(99_999), Err(Failure::WrongParts));
    assert_eq!(grow(100_000), Err(Failure::TooMuchMemory));
}

#[test]
fn calls_inside_calls_are_stopped() {
    let deeper = "(call $read (local.get $place) (local.get $length))";
    assert_eq!(read(&reader(deeper)), Err(Failure::Stopped));
}

#[test]
fn a_plugin_that_traps_is_an_error() {
    for trap in [
        "unreachable",
        "(drop (i32.div_u (i32.const 1) (i32.const 0))) i64.const 0",
        "(i64.load (i32.const -1))",
    ] {
        assert_eq!(read(&reader(trap)), Err(Failure::Stopped), "{trap}");
    }
}

#[test]
fn a_name_that_does_not_fit_in_the_list_is_an_error() {
    let reading = echo().read(&[(&"a".repeat(256), b"")], &WANTED);
    assert_eq!(reading.result, Err(Failure::TooMuchMemory));
}

// Always the same

#[test]
fn nothing_stays_between_two_files() {
    // It counts in its memory and in a global, and answers with a part whose content is both.
    let count = "(i32.store8 (i32.const 8) (i32.add (i32.load8_u (i32.const 8)) (i32.const 1)))
         (global.set $calls (i32.add (global.get $calls) (i32.const 1)))
         (i32.store8 (i32.const 9) (global.get $calls))
         (i64.const 10)";
    let data = r#"(data (i32.const 0) "\03kar\02\00\00\00\00\00")"#;
    let global = "(global $calls (mut i32) (i32.const 0))";
    let plugin = plugin_with(&[MEMORY, data, global, SPACE, &read_call(count)]);
    for _ in 0..3 {
        assert_eq!(read(&plugin), kar(&[1, 1]));
    }
}

/// Mixes the file into a number with a fraction, and one that is none, for 1,000 rounds.
const MIX: &str = "(local $n i32) (local $x f64)
    (local.set $n (i32.const 1000))
    (loop $again
      (local.set $x (f64.add
        (f64.sqrt (f64.mul (local.get $x) (f64.const 1.1)))
        (f64.convert_i32_u (i32.load8_u (i32.add (local.get $place)
          (i32.rem_u (local.get $n) (local.get $length)))))))
      (br_if $again (local.tee $n (i32.sub (local.get $n) (i32.const 1)))))
    (i32.store (i32.const 0) (i32.const 0x72616b03)) ;; 3, k, a, r
    (i32.store (i32.const 4) (i32.const 16))
    (f64.store (i32.const 8) (local.get $x))
    (f64.store (i32.const 16) (f64.div (f64.const 0) (f64.const -0)))
    (i64.const 24)";

#[test]
fn the_same_file_gives_the_same_answer_and_steps_on_every_computer() {
    let expected = Reading {
        // The first number was worked out without a plugin. The second one is the one way to write "no number".
        result: kar(&[
            208, 6, 37, 199, 95, 237, 93, 64, 0, 0, 0, 0, 0, 0, 0xF8, 0x7F,
        ]),
        steps: 19021,
        memory: 2 * PAGE,
    };
    let plugin = reader(MIX);
    assert_eq!(plugin.read(FILE, &WANTED), expected);
    assert_eq!(plugin.read(FILE, &WANTED), expected);
    assert_eq!(reader(MIX).read(FILE, &WANTED), expected);
}

#[test]
fn a_plugin_reads_from_many_threads_at_once() {
    let plugin = Arc::new(echo());
    let expected = plugin.read(FILE, &WANTED);
    let threads: Vec<_> = (0..4)
        .map(|_| {
            let plugin = plugin.clone();
            std::thread::spawn(move || plugin.read(FILE, &WANTED))
        })
        .collect();
    for thread in threads {
        assert_eq!(thread.join().unwrap(), expected);
    }
}

#[test]
fn a_reading_says_how_much_memory_the_plugin_had() {
    let grown = reader("(drop (memory.grow (i32.const 5))) unreachable");
    let reading = grown.read(FILE, &WANTED);
    assert_eq!(reading.memory, 7 * PAGE);
    assert_eq!(reading.result, Err(Failure::Stopped));
}

#[test]
fn every_failure_has_its_code() {
    for (failure, code) in [
        (Failure::Cancelled, "plugin-off"),
        (Failure::TooManySteps, "plugin-steps"),
        (Failure::TooMuchMemory, "plugin-memory"),
        (Failure::NoFreeMemory, "no-free-memory"),
        (Failure::Stopped, "plugin-stopped"),
        (Failure::OutsideMemory, "plugin-answer"),
        (Failure::TooLong, "plugin-answer"),
        (Failure::WrongParts, "plugin-answer"),
        (Failure::Refused("why".into()), "plugin-refused"),
    ] {
        assert_eq!(failure.code(), code);
    }
}
