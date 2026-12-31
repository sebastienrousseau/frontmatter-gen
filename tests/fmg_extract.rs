// Copyright © 2026 frontmatter-gen contributors. All rights reserved.
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `fmg extract` prints the front matter, and nothing else, to the
//! standard output; messages go to the standard error.

#![cfg(feature = "cli")]

use std::fs;
use std::process::{Command, Output};
use tempfile::TempDir;

const POST: &str = "---\ntitle: Hello\ndraft: false\n---\nThe body.\n";

/// Runs `fmg` in a folder that holds `post.md`, with the default log.
fn fmg_in(folder: &TempDir, args: &[&str]) -> Output {
    fs::write(folder.path().join("post.md"), POST).unwrap();
    Command::new(env!("CARGO_BIN_EXE_fmg"))
        .args(args)
        .current_dir(folder.path())
        .env_remove("RUST_LOG")
        .output()
        .expect("fmg should run")
}

/// What `fmg extract post.md --format FORMAT` prints.
fn printed_as(format: &str) -> String {
    let folder = TempDir::new().unwrap();
    let out =
        fmg_in(&folder, &["extract", "post.md", "--format", format]);
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn extract_prints_only_the_front_matter() {
    let json: serde_json::Value =
        serde_json::from_str(&printed_as("json")).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"title": "Hello", "draft": false})
    );

    let toml: toml::Table = printed_as("toml").parse().unwrap();
    assert_eq!(toml["title"].as_str(), Some("Hello"));
    assert_eq!(toml["draft"].as_bool(), Some(false));
    assert_eq!(toml.len(), 2);

    let yaml = printed_as("yaml");
    let mut lines: Vec<&str> = yaml.lines().collect();
    lines.sort_unstable();
    assert_eq!(lines, ["draft: false", "title: Hello"]);
}

#[test]
fn printed_front_matter_ends_with_one_line_break() {
    for format in ["yaml", "toml", "json"] {
        let text = printed_as(format);
        assert!(text.ends_with('\n'), "{format}: {text:?}");
        assert!(!text.ends_with("\n\n"), "{format}: {text:?}");
    }
}

#[test]
fn messages_of_extract_go_to_the_standard_error() {
    let folder = TempDir::new().unwrap();
    let out = fmg_in(&folder, &["extract", "post.md"]);
    let messages = String::from_utf8(out.stderr).unwrap();
    assert!(messages.contains("Process completed successfully"));
    assert!(!messages.contains("title: Hello"), "{messages}");
    assert!(!messages.contains("The body."), "{messages}");
}

#[test]
fn extract_into_a_file_prints_nothing() {
    let folder = TempDir::new().unwrap();
    let out = fmg_in(
        &folder,
        &["extract", "post.md", "--output", "out.yaml"],
    );
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
    let written =
        fs::read_to_string(folder.path().join("out.yaml")).unwrap();
    assert!(written.contains("title: Hello"), "{written}");
}

#[test]
fn a_failed_extract_prints_nothing_to_the_standard_output() {
    let folder = TempDir::new().unwrap();
    for args in [
        ["extract", "none.md", "--format", "yaml"],
        ["extract", "post.md", "--format", "xml"],
    ] {
        let out = fmg_in(&folder, &args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        assert!(out.stdout.is_empty(), "{args:?}: {out:?}");
        assert!(!out.stderr.is_empty(), "{args:?}: {out:?}");
    }
}
