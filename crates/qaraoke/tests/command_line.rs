//! Starts the program itself, only in ways that end before it opens a window or the library.

use std::process::{Command, Output};

fn qaraoke(argument: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_qaraoke"))
        .arg(argument)
        .output()
        .unwrap()
}

#[test]
fn a_wrong_command_line_ends_with_the_usage() {
    let output = qaraoke("--help");
    assert!(!output.status.success());
    let message = String::from_utf8_lossy(&output.stderr);
    assert!(message.contains("usage: qaraoke"), "{message}");
}

#[test]
fn a_call_of_the_setup_ends_well() {
    let output = qaraoke("--veloapp-install");
    assert!(output.status.success(), "{output:?}");
}
