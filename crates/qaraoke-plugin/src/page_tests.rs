//! docs/plugins.md shows the bytes of one example, for people who do not use this kit.

use crate::{
    api::{Part, write_parts},
    call::Exchange,
};

const PAGE: &str = include_str!("../../../docs/plugins.md");

fn hex(bytes: &[u8]) -> String {
    let bytes = bytes.iter().map(|byte| format!("{byte:02x}"));
    bytes.collect::<Vec<_>>().join(" ")
}

/// The bytes in a row of a table on the page: all that is between backticks and only has numbers.
fn row(name: &str) -> String {
    let mut rows = PAGE.lines().filter(|line| line.trim().starts_with("| `0"));
    let row = rows.find(|line| line.contains(&format!("(`{name}`)")));
    let numbers = row.expect(name).split('`').skip(1).step_by(2);
    let is_hex = |text: &&str| text.split(' ').all(|byte| byte.len() == 2);
    numbers.filter(is_hex).collect::<Vec<_>>().join(" ")
}

#[test]
fn the_bytes_on_the_page_are_right() {
    let files: [Part; 2] = [("lrc", b"[00:01]la"), ("mid", b"MThd")];
    for file in files {
        assert_eq!(row(file.0), hex(&write_parts(&[file]).unwrap()));
    }
    let length = write_parts(&files).unwrap().len();
    assert!(PAGE.contains(&format!("`qaraoke_space({length})`")));
    assert!(PAGE.contains(&format!("`qaraoke_read(65536, {length})`")));

    let answer = write_parts(&[("error", b"no words")]).unwrap();
    assert_eq!(row("error"), hex(&answer));
    assert!(PAGE.contains(&format!("these {} bytes to the place 65792", answer.len())));
    let number = (65_792 << 32) | answer.len() as u64;
    assert!(PAGE.contains(&format!("`0x{number:016x}`")));

    // The kit gives the same answer for these files.
    let exchange = Exchange::new();
    exchange.space(0);
    let given = exchange.read(|_| Err("no words".into()));
    assert_eq!(given as u32, answer.len() as u32);
}
