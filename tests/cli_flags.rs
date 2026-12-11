//! The desktop binary answers `--version` and `--help` and refuses unknown arguments,
//! all before it opens a window. These tests run the real binary to check that.

use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_pinpoint-desktop"))
        .args(args)
        .output()
        .expect("the desktop binary starts")
}

#[test]
fn version_prints_the_crate_version_and_exits_successfully() {
    let output = run(&["--version"]);
    assert!(output.status.success(), "exit status {:?}", output.status);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(
        stdout.trim(),
        format!("pinpoint-desktop {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn the_short_version_flag_is_the_same() {
    let long = run(&["--version"]);
    let short = run(&["-V"]);
    assert_eq!(long.stdout, short.stdout);
}

#[test]
fn help_names_every_option_and_exits_successfully() {
    let output = run(&["--help"]);
    assert!(output.status.success(), "exit status {:?}", output.status);
    let text = String::from_utf8_lossy(&output.stderr);
    for option in ["--backend", "--screenshot", "--version", "--help"] {
        assert!(text.contains(option), "help does not mention {option}");
    }
}

#[test]
fn an_unknown_argument_is_refused_with_a_hint() {
    let output = run(&["--no-such-option"]);
    assert!(!output.status.success());
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("unknown argument"), "{text}");
    assert!(text.contains("try --help"), "{text}");
}
