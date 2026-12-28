//! `cargo xtask fuzz`: the fuzz targets of `tests/fuzz/` with cargo-fuzz (libFuzzer, inputs guided by the
//! coverage), one after the other, for a limited time each. The stable toolchain is enough: only the
//! address sanitizer (`--asan`) needs a nightly one.
//!
//! The inputs found are kept in `tests/fuzz/corpus/`, the next run starts from them; an input that fails is
//! written to `tests/fuzz/artifacts/` (both git-ignored).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::task::{Args, Task};
use crate::toolchain::cargo_tools::{self, FUZZ, Found};
use crate::util::{Result, cargo, exec, root};

pub(crate) const TASK: Task = Task {
    name: "fuzz",
    about: "fuzz the library and set / unset with cargo-fuzz: hostile files, encryption round trips, edits",
    usage: "[decrypt] [round_trip] [edit] [--time=SECONDS] [--replay=FILE] [--asan] [--local-tools]",
    run,
};

/// A fuzz target (`tests/fuzz/fuzz_targets/<name>.rs`).
struct Target {
    name: &'static str,
    /// Files to start from, besides `tests/fuzz/seeds/<name>` and `tests/fuzz/regressions/<name>`.
    references: Option<&'static str>,
}

const TARGETS: &[Target] = &[
    Target {
        name: "decrypt",
        references: Some("crates/sops-mini/tests/sops_reference/encrypted"),
    },
    Target {
        name: "round_trip",
        references: Some("crates/sops-mini/tests/sops_reference/clear"),
    },
    Target {
        name: "edit",
        references: None,
    },
];

/// Time given to each target, in seconds, by default.
const TIME: u32 = 60;

/// Limits of libFuzzer: size of an input (the reference files fit), and seconds after which an input
/// counts as a hang.
const LIMITS: [&str; 2] = ["-max_len=8192", "-timeout=10"];

fn run(args: &Args) -> Result<()> {
    let targets = select(args.words())?;
    let time: u32 = match args.value("--time") {
        // 0 would mean no limit for libFuzzer.
        Some(time) => time
            .parse()
            .ok()
            .filter(|&time| time > 0)
            .ok_or_else(|| format!("--time={time}: a number of seconds"))?,
        None => TIME,
    };
    let asan = args.flag("--asan");
    let tool = cargo_tools::require(&FUZZ, args.flag("--local-tools"))?;

    if let Some(file) = args.value("--replay") {
        let [target] = targets[..] else {
            return Err("--replay=FILE needs the name of its target".into());
        };
        let file = fs::canonicalize(file).map_err(|error| format!("{file}: {error}"))?;
        return exec(cargo_fuzz(&tool, asan)?.arg(target.name).arg(file));
    }

    let mut failed = Vec::new();
    for target in targets {
        println!("\n== {} ({time} s)", target.name);
        let corpus = root().join("tests/fuzz/corpus").join(target.name);
        fs::create_dir_all(&corpus)?;
        let result = exec(
            cargo_fuzz(&tool, asan)?
                .arg(target.name)
                // libFuzzer writes the new inputs to the first directory.
                .arg(corpus)
                .args(seeds(&root(), target))
                .arg("--")
                .arg(format!("-max_total_time={time}"))
                .arg(format!(
                    "-dict={}",
                    root().join("tests/fuzz/dictionary.txt").display()
                ))
                .args(LIMITS)
                .args(["-print_final_stats=1", "-verbosity=0"]),
        );
        if result.is_err() {
            failed.push(target.name);
        }
    }
    if failed.is_empty() {
        println!("\nfuzz: OK");
        return Ok(());
    }
    Err(format!(
        "failed: {}. The inputs are in tests/fuzz/artifacts/: replay one with `cargo xtask fuzz TARGET \
         --replay=FILE`, and once fixed, add it to tests/fuzz/regressions/TARGET/, which `cargo test` \
         replays",
        failed.join(", ")
    )
    .into())
}

/// The targets named, or all of them.
fn select<'a>(names: impl Iterator<Item = &'a str>) -> Result<Vec<&'static Target>> {
    let mut targets = Vec::new();
    for name in names {
        let target = TARGETS
            .iter()
            .find(|target| target.name == name)
            .ok_or_else(|| {
                let known: Vec<_> = TARGETS.iter().map(|target| target.name).collect();
                format!("unknown target \"{name}\": {}", known.join(", "))
            })?;
        targets.push(target);
    }
    if targets.is_empty() {
        targets.extend(TARGETS);
    }
    Ok(targets)
}

/// Directories of the files a target starts from.
fn seeds(root: &Path, target: &Target) -> Vec<PathBuf> {
    ["tests/fuzz/seeds", "tests/fuzz/regressions"]
        .iter()
        .map(|directory| root.join(directory).join(target.name))
        .chain(target.references.map(|directory| root.join(directory)))
        .collect()
}

/// `cargo fuzz run`, up to the name of the target.
fn cargo_fuzz(tool: &Found, asan: bool) -> Result<Command> {
    let mut command = if asan {
        // The `cargo` of rustup, not the one that started xtask: it picks the toolchain.
        let mut command = Command::new("cargo");
        command
            .current_dir(root())
            .env("RUSTUP_TOOLCHAIN", "nightly");
        command
    } else {
        cargo()
    };
    command
        .env("PATH", tool.path_env()?)
        .args(["fuzz", "run", "--sanitizer"])
        .arg(if asan { "address" } else { "none" })
        .arg("--fuzz-dir")
        .arg(root().join("tests/fuzz"))
        .arg("--target-dir")
        .arg(root().join("target/fuzz"));
    Ok(command)
}

#[cfg(test)]
#[path = "fuzz_tests.rs"]
mod tests;
