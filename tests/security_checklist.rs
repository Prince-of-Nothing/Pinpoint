//! Every ticked box in `docs/SECURITY.md` names its evidence, and the evidence exists.
//! A tick is a claim about the code, so this keeps the checklist from getting ahead of
//! the repository: a renamed or deleted file fails the gate until the doc is corrected.

use std::fs;
use std::path::Path;

const CHECKLIST: &str = "docs/SECURITY.md";

/// Extensions that mark a backticked span as a file in this repository.
const FILE_EXTENSIONS: &[&str] = &[
    ".rs", ".md", ".yml", ".ps1", ".sh", ".json", ".toml", ".example",
];

fn repo_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The text between each pair of backticks on one line.
fn code_spans(line: &str) -> Vec<&str> {
    line.split('`')
        .enumerate()
        .filter(|(index, _)| index % 2 == 1)
        .map(|(_, span)| span)
        .collect()
}

/// `true` for a span that names one file: no spaces, no glob, and a path or a known
/// extension. Environment variable names and test names are not files.
fn names_a_file(span: &str) -> bool {
    !span.contains(char::is_whitespace)
        && !span.contains('*')
        && !span.contains('=')
        && (span.contains('/') || FILE_EXTENSIONS.iter().any(|ext| span.ends_with(ext)))
}

#[test]
fn every_ticked_item_names_evidence_that_exists() {
    let text = fs::read_to_string(repo_root().join(CHECKLIST)).expect("the checklist is readable");
    let mut problems = Vec::new();
    let mut ticked = 0;

    for line in text
        .lines()
        .filter(|line| line.trim_start().starts_with("- [x]"))
    {
        ticked += 1;
        let Some((_, evidence)) = line.split_once("Evidence:") else {
            problems.push(format!("ticked without Evidence: {line}"));
            continue;
        };
        let files: Vec<&str> = code_spans(evidence)
            .into_iter()
            .filter(|span| names_a_file(span))
            .collect();
        if files.is_empty() {
            problems.push(format!("Evidence names no file: {line}"));
        }
        for file in files {
            let path = repo_root().join(file);
            if !path.exists() {
                problems.push(format!("evidence file is missing: {file}"));
            } else if file.starts_with("tests/") {
                let source = fs::read_to_string(&path).unwrap_or_default();
                if !source.contains("#[test]") && !source.contains("#[tokio::test]") {
                    problems.push(format!("evidence test file has no test: {file}"));
                }
            }
        }
    }

    assert!(ticked > 0, "no ticked items in {CHECKLIST}");
    assert!(
        problems.is_empty(),
        "{CHECKLIST} overstates the repository:\n{}",
        problems.join("\n")
    );
}
