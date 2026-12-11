//! Log calls in the server, the security modules and the service binaries must not name
//! secrets. A password, token, session ID, recovery code or one-time code written to a log
//! outlives the session it belonged to, and log shipping spreads it further.
//!
//! This is a text check, not a proof: it reads each `println!`, `eprintln!` and `tracing`
//! call's arguments and fails when one mentions a secret-like name.

use std::fs;
use std::path::{Path, PathBuf};

/// Macro openers whose arguments are written to a log or to the console.
const LOG_CALLS: &[&str] = &[
    "println!(",
    "eprintln!(",
    "print!(",
    "eprint!(",
    "trace!(",
    "debug!(",
    "info!(",
    "warn!(",
    "error!(",
];

/// Substrings that name a secret. Matched case-insensitively against the arguments.
const SECRET_WORDS: &[&str] = &[
    "password",
    "passwd",
    "secret",
    "token",
    "session_id",
    "sessionid",
    "recovery",
    "totp",
    "csrf",
    "cookie",
    "otp",
];

/// The argument text of every log call in `source`, from just after its opening
/// parenthesis to the matching closing parenthesis.
fn log_arguments(source: &str) -> Vec<&str> {
    let mut found = Vec::new();
    for opener in LOG_CALLS {
        let mut from = 0;
        while let Some(at) = source[from..].find(opener) {
            let start = from + at + opener.len();
            let mut depth = 1usize;
            let mut end = source.len();
            for (offset, byte) in source[start..].bytes().enumerate() {
                match byte {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        if depth == 0 {
                            end = start + offset;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            found.push(&source[start..end]);
            from = start;
        }
    }
    found
}

/// Secret-like words that a log call's arguments mention, lowercased.
fn secret_mentions(arguments: &str) -> Vec<&'static str> {
    let lower = arguments.to_ascii_lowercase();
    SECRET_WORDS
        .iter()
        .copied()
        .filter(|word| lower.contains(word))
        .collect()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory is readable") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn log_arguments_are_split_at_the_matching_parenthesis() {
    let source = r#"warn!("a {} (b)", x); info!("c");"#;
    // Order follows the macro names, not the source, so compare sorted.
    let mut calls = log_arguments(source);
    calls.sort_unstable();
    assert_eq!(calls, vec![r#""a {} (b)", x"#, r#""c""#]);
}

#[test]
fn a_planted_secret_in_a_log_call_is_reported() {
    let planted = r#"tracing::info!("user {id} password={pw}");"#;
    let mentions: Vec<&str> = log_arguments(planted)
        .into_iter()
        .flat_map(secret_mentions)
        .collect();
    assert_eq!(mentions, vec!["password"]);
}

#[test]
fn server_security_and_binary_logs_name_no_secrets() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    for dir in ["server", "security", "bin"] {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(
        files.len() > 20,
        "expected the server, security and binary sources, found {}",
        files.len()
    );

    let mut violations = Vec::new();
    for file in &files {
        let source = fs::read_to_string(file).expect("source is readable");
        for arguments in log_arguments(&source) {
            let mentions = secret_mentions(arguments);
            if !mentions.is_empty() {
                let shown = file
                    .strip_prefix(env!("CARGO_MANIFEST_DIR"))
                    .unwrap_or(file);
                violations.push(format!(
                    "{}: log call mentions {:?}: {}",
                    shown.display(),
                    mentions,
                    arguments.trim().lines().next().unwrap_or("")
                ));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "log calls that name secrets:\n{}",
        violations.join("\n")
    );
}
