//! Starts the program itself, only in ways that end before it opens a window or the library.

use std::process::{Command, Output};

fn qaraoke(argument: &str) -> Output {
    with(&[argument])
}

fn with(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_qaraoke"))
        .args(arguments)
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

#[test]
fn a_package_is_checked_and_packed_from_the_terminal() {
    let plugins = concat!(env!("CARGO_MANIFEST_DIR"), "/../../plugins");
    let folder = std::env::temp_dir().join(format!("qaraoke-terminal-{}", std::process::id()));
    let made = folder.join("stage");
    std::fs::create_dir_all(&made).unwrap();
    for file in std::fs::read_dir(format!("{plugins}/temple-fair")).unwrap() {
        let file = file.unwrap();
        std::fs::copy(file.path(), made.join(file.file_name())).unwrap();
    }
    let made = made.to_str().unwrap();
    let checked = with(&["--check", made]);
    let packed = with(&["--pack", made]);
    let is_there = folder.join("temple-fair.qaraoke").is_file();
    std::fs::remove_dir_all(&folder).unwrap();
    let said = String::from_utf8_lossy(&checked.stdout);
    assert!(checked.status.success() && said.contains("/ 200"), "{said}");
    assert!(packed.status.success() && is_there, "{packed:?}");
    // It is gone now.
    let checked = with(&["--check", made]);
    assert!(!checked.status.success() && !checked.stdout.is_empty());
}
