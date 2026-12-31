//! The binary answers from the command line.
#![allow(clippy::unwrap_used, reason = "test helpers may panic")]

use std::process::{Command, Output};

fn hydor(argument: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_hydor"))
        .arg(argument)
        .output()
        .unwrap()
}

#[test]
fn prints_version() {
    let output = hydor("--version");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), "hydor 0.1.0\n");
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn unknown_argument_exits_with_one() {
    let output = hydor("--nope");
    assert_eq!(output.stdout, b"");
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("hydor --version")
    );
    assert_eq!(output.status.code(), Some(1));
}
