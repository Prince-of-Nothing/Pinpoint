//! Relative links in the Markdown files must point at files that exist. A renamed or
//! deleted document then fails the gate instead of leaving a dead link behind.
//!
//! Only relative targets are checked. Web links are not fetched, so the test needs no
//! network. Fragments (`#section`) and queries are dropped before the file check.

use std::fs;
use std::path::{Path, PathBuf};

/// Directories that hold build output, scratch files or vendored text, not documentation.
const SKIPPED_DIRS: &[&str] = &[
    "target",
    "data",
    ".git",
    "node_modules",
    "vendor",
    "dist",
    "goal",
];

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("directory is readable") {
        let path = entry.expect("directory entry").path();
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() {
            if !SKIPPED_DIRS.contains(&name.as_str()) {
                markdown_files(&path, out);
            }
        } else if name.ends_with(".md") {
            out.push(path);
        }
    }
}

/// The relative targets of every `](target)` link in `text`, without fragments or queries.
fn relative_targets(text: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let after = &rest[at + 2..];
        let Some(end) = after.find(')') else {
            break;
        };
        // The first word is the target; an optional `"title"` follows it.
        let first = after[..end].split_whitespace().next().unwrap_or("");
        rest = &after[end..];
        let lower = first.to_ascii_lowercase();
        let external = ["http:", "https:", "mailto:", "tel:"]
            .iter()
            .any(|scheme| lower.starts_with(scheme));
        if first.is_empty() || external || first.starts_with('#') {
            continue;
        }
        let path = first.split(['#', '?']).next().unwrap_or("");
        if !path.is_empty() {
            targets.push(path.to_string());
        }
    }
    targets
}

#[test]
fn relative_targets_drop_web_links_fragments_and_titles() {
    let text = "[a](docs/x.md#top) [b](https://example.com/y) [c](#here) \
                [d](../z.md \"Title\") [e](mailto:a@b.c) [f](q.md?raw=1)";
    assert_eq!(relative_targets(text), vec!["docs/x.md", "../z.md", "q.md"]);
}

#[test]
fn every_relative_link_points_at_a_file_that_exists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    markdown_files(root, &mut files);
    assert!(
        files.len() > 20,
        "expected the project's Markdown files, found {}",
        files.len()
    );

    let mut broken = Vec::new();
    for file in &files {
        let text = fs::read_to_string(file).expect("Markdown file is readable");
        let folder = file.parent().expect("a Markdown file has a folder");
        for target in relative_targets(&text) {
            if !folder.join(&target).exists() {
                let shown = file.strip_prefix(root).unwrap_or(file);
                broken.push(format!("{} -> {target}", shown.display()));
            }
        }
    }
    assert!(
        broken.is_empty(),
        "broken relative links:\n{}",
        broken.join("\n")
    );
}
