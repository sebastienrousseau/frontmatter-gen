// Copyright © 2026 frontmatter-gen contributors. All rights reserved.
// SPDX-License-Identifier: Apache-2.0 OR MIT

//! `fmg --help` and `fmg --version` print to the standard output and end
//! with 0; a wrong argument does not.

#![cfg(feature = "cli")]

use std::process::{Command, Output};

fn fmg(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_fmg"))
        .args(args)
        .env("RUST_LOG", "off")
        .output()
        .expect("fmg should run")
}

/// What `fmg` prints; it must end with 0 and be silent on the standard
/// error.
fn stdout_of(args: &[&str]) -> String {
    let out = fmg(args);
    assert!(out.status.success(), "fmg {args:?}: {out:?}");
    assert!(out.stderr.is_empty(), "fmg {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn help_goes_to_the_standard_output() {
    for (args, usage) in [
        (vec!["--help"], "Usage: fmg <COMMAND>"),
        (vec!["-h"], "Usage: fmg <COMMAND>"),
        (vec!["extract", "--help"], "Usage: fmg extract"),
        (vec!["validate", "--help"], "Usage: fmg validate"),
    ] {
        let help = stdout_of(&args);
        assert!(help.contains(usage), "fmg {args:?}: {help}");
    }
}

#[test]
fn version_goes_to_the_standard_output() {
    let version = format!("fmg {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(stdout_of(&["--version"]), version);
    assert_eq!(stdout_of(&["-V"]), version);
}

#[test]
fn wrong_argument_ends_with_1() {
    let out = fmg(&["extract"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
}
