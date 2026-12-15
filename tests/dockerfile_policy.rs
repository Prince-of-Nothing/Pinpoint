//! Container policy for the Dockerfiles at the repository root. A broken image should
//! fail the gate, not a release: every base image has an explicit tag or digest,
//! service images run as a non-root user with a health check, and no secret is baked
//! into an `ENV` line.

use std::fs;
use std::path::PathBuf;

/// The API images. The desktop client image has no health endpoint, so it is not
/// held to the service rules (it still follows the tag and secret rules).
const SERVICE_IMAGES: &[&str] = &["Dockerfile.server", "Dockerfile.service"];

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every `Dockerfile*` at the repository root, read as text. Found by name, so a new
/// image is checked without editing this file.
fn dockerfiles() -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = fs::read_dir(repo_root())
        .expect("the repository root is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("Dockerfile"))
        .map(|name| {
            let text = fs::read_to_string(repo_root().join(&name))
                .unwrap_or_else(|error| panic!("read {name}: {error}"));
            (name, text)
        })
        .collect();
    found.sort();
    assert!(
        !found.is_empty(),
        "no Dockerfile found at the repository root"
    );
    found
}

/// The instruction keyword and its arguments, for each non-comment line.
fn instructions(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let (keyword, rest) = line.split_once(char::is_whitespace)?;
            Some((keyword.to_ascii_uppercase(), rest.trim().to_string()))
        })
        .collect()
}

/// Base images that are not earlier build stages, with their `AS` alias recorded so a
/// later `FROM <alias>` is recognised as a stage, not an image.
fn external_base_images(text: &str) -> Vec<String> {
    let mut stages: Vec<String> = Vec::new();
    let mut images = Vec::new();
    for (keyword, args) in instructions(text) {
        if keyword != "FROM" {
            continue;
        }
        let words: Vec<&str> = args
            .split_whitespace()
            .filter(|word| !word.starts_with("--"))
            .collect();
        let Some(image) = words.first().copied() else {
            continue;
        };
        let alias = words
            .iter()
            .position(|word| word.eq_ignore_ascii_case("AS"))
            .and_then(|at| words.get(at + 1))
            .map(|name| name.to_ascii_lowercase());
        if !stages.contains(&image.to_ascii_lowercase()) {
            images.push(image.to_string());
        }
        if let Some(alias) = alias {
            stages.push(alias);
        }
    }
    images
}

/// `true` when the reference pins a digest, or names a tag other than `latest`.
/// A tag may itself be a build argument such as `${DEBIAN_VERSION}`.
fn is_pinned(image: &str) -> bool {
    if image.contains('@') {
        return true;
    }
    let last_segment = image.rsplit('/').next().unwrap_or(image);
    match last_segment.split_once(':') {
        Some((_, tag)) => !tag.is_empty() && tag != "latest",
        None => false,
    }
}

/// The user named by the last `USER` instruction, without a group.
fn final_user(text: &str) -> Option<String> {
    instructions(text)
        .into_iter()
        .rev()
        .find(|(keyword, _)| keyword == "USER")
        .map(|(_, args)| args.split(':').next().unwrap_or("").trim().to_string())
}

#[test]
fn every_base_image_has_an_explicit_tag_or_digest() {
    let mut unpinned = Vec::new();
    for (name, text) in dockerfiles() {
        for image in external_base_images(&text) {
            if !is_pinned(&image) {
                unpinned.push(format!("{name}: FROM {image}"));
            }
        }
    }
    assert!(
        unpinned.is_empty(),
        "base images without a tag or digest (or with :latest):\n{}",
        unpinned.join("\n")
    );
}

#[test]
fn service_images_run_as_a_non_root_user_with_a_health_check() {
    for name in SERVICE_IMAGES {
        let text = fs::read_to_string(repo_root().join(name))
            .unwrap_or_else(|error| panic!("read {name}: {error}"));
        match final_user(&text) {
            Some(user) if !user.is_empty() && user != "root" && user != "0" => {}
            other => panic!("{name}: the final USER is {other:?}, expected a non-root user"),
        }
        assert!(
            instructions(&text)
                .iter()
                .any(|(keyword, _)| keyword == "HEALTHCHECK"),
            "{name} has no HEALTHCHECK instruction"
        );
    }
}

#[test]
fn no_image_bakes_a_secret_into_an_env_line() {
    const SECRET_WORDS: &[&str] = &["PASSWORD", "SECRET", "TOKEN", "PRIVATE_KEY"];
    let mut baked = Vec::new();
    for (name, text) in dockerfiles() {
        for (keyword, args) in instructions(&text) {
            if keyword != "ENV" {
                continue;
            }
            for pair in args.split_whitespace() {
                let Some((key, value)) = pair.split_once('=') else {
                    continue;
                };
                let names_a_secret = SECRET_WORDS
                    .iter()
                    .any(|word| key.to_ascii_uppercase().contains(word));
                if names_a_secret && !value.is_empty() && !value.starts_with("${") {
                    baked.push(format!("{name}: ENV {key}"));
                }
            }
        }
    }
    assert!(
        baked.is_empty(),
        "secret values set in ENV lines:\n{}",
        baked.join("\n")
    );
}
