//! `cargo xtask verify`: every check of the CI on the sources (format, lints, tests, documentation),
//! for the whole workspace and for the library alone.

use std::fs;

use crate::task::{Args, Task};
use crate::util::{Result, cargo, exec, root};

pub(crate) const TASK: Task = Task {
    name: "verify",
    about: "fmt check, clippy, tests and docs (workspace, then the library without optional features)",
    usage: "",
    run,
};

/// In the workspace, the command-line crate enables every feature of the library: the library is
/// also checked alone, without its optional features.
const LIBRARY: &str = "sops-mini";

/// Full output of the tests, relative to the workspace root.
const TEST_LOG: &str = "target/verify-test.log";

fn run(_: &Args) -> Result<()> {
    step("cargo fmt --check");
    exec(cargo().args(["fmt", "--all", "--check"]))?;

    step("cargo clippy (workspace, all features)");
    exec(
        cargo()
            .args([
                "clippy",
                "--workspace",
                "--all-targets",
                "--all-features",
                "--locked",
            ])
            .args(DENY_WARNINGS),
    )?;
    step("cargo clippy (library without optional features)");
    exec(
        cargo()
            .args(["clippy", "-p", LIBRARY, "--all-targets", "--locked"])
            .args(DENY_WARNINGS),
    )?;

    step("cargo test");
    test(&[
        &["test", "--workspace", "--all-features", "--locked"],
        &["test", "-p", LIBRARY, "--locked"],
    ])?;

    step("cargo doc");
    exec(
        cargo()
            .args([
                "doc",
                "--workspace",
                "--all-features",
                "--no-deps",
                "--locked",
                "--quiet",
            ])
            .env("RUSTDOCFLAGS", "-D warnings"),
    )?;

    println!("\nverify: OK");
    Ok(())
}

const DENY_WARNINGS: [&str; 3] = ["--", "-D", "warnings"];

/// Runs the test commands with their output in `TEST_LOG`; prints the summaries, or the failures.
fn test(commands: &[&[&str]]) -> Result<()> {
    let mut text = String::new();
    let mut success = true;
    for arguments in commands {
        let output = cargo().args(*arguments).output()?;
        text.push_str(&String::from_utf8_lossy(&output.stdout));
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        success &= output.status.success();
    }
    let log = root().join(TEST_LOG);
    if let Some(directory) = log.parent() {
        fs::create_dir_all(directory)?;
    }
    fs::write(&log, &text)?;

    let shown = |line: &&str| {
        if success {
            line.starts_with("test result")
        } else {
            line.starts_with("error")
                || line.starts_with("---- ")
                || line.contains("panicked")
                || line.contains("FAILED")
        }
    };
    for line in text.lines().filter(shown).take(40) {
        println!("{line}");
    }
    if success {
        Ok(())
    } else {
        Err(format!("tests failed (full output: {TEST_LOG})").into())
    }
}

fn step(name: &str) {
    println!("\n== {name}");
}
