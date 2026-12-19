//! `cargo xtask dist`: `.deb` and `.rpm` packages of the command-line tool, for `x86_64` and `aarch64`,
//! in `target/dist/` with their `SHA256SUMS`.
//!
//! The binary is static (musl), cross-built with cargo-zigbuild: the same package installs on
//! Debian 13+ and RHEL 9+ (and its rebuilds), whatever their C library. The packages hold
//! `/usr/bin/sops-mini`, the man page, the bash, zsh and fish completions, the README and the
//! license; their content is set in `[package.metadata.deb]` and `[package.metadata.generate-rpm]` of
//! `crates/sops-mini-cli/Cargo.toml`.
//!
//! `--pre LABEL` packages a pre-release: the package version becomes `X.Y.Z~LABEL` (for example
//! `0.2.0~dev.20261219.abc1234`), which Debian and RPM sort before `X.Y.Z`, so that a pre-release
//! never replaces a release. The binary itself still reports `X.Y.Z`.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::task::{Args, Task};
use crate::toolchain::cargo_tools::{self, DEB, GENERATE_RPM, ZIGBUILD};
use crate::toolchain::zig;
use crate::util::{Result, cargo, exec, root};

pub(crate) const TASK: Task = Task {
    name: "dist",
    about: ".deb and .rpm packages of sops-mini (static musl binary, x86_64 and aarch64) in target/dist/",
    usage: "[--arch x86_64|aarch64] [--pre LABEL] [--local-tools]",
    run,
};

/// Architectures packaged: name given to `--arch`, Rust target.
const TARGETS: &[(&str, &str)] = &[
    ("x86_64", "x86_64-unknown-linux-musl"),
    ("aarch64", "aarch64-unknown-linux-musl"),
];

/// Cargo profile of the packaged binary (workspace `Cargo.toml`).
const PROFILE: &str = "release-lto";

/// Where the packages go, relative to the workspace root.
const OUTPUT: &str = "target/dist";

const PACKAGE: &str = "sops-mini-cli";

fn run(args: &Args) -> Result<()> {
    let targets: Vec<&str> = match args.value("--arch") {
        None => TARGETS.iter().map(|(_, target)| *target).collect(),
        Some(arch) => vec![
            TARGETS
                .iter()
                .find(|(name, _)| *name == arch)
                .map(|(_, target)| *target)
                .ok_or_else(|| format!("--arch {arch}: x86_64 or aarch64"))?,
        ],
    };

    let pre = match args.value("--pre") {
        None => None,
        Some(label) => {
            check_label(label)?;
            Some(format!("{}~{label}", workspace_version()?))
        }
    };

    for target in &targets {
        exec(Command::new("rustup").args(["target", "add", target]))?;
    }
    let local_only = args.flag("--local-tools");
    let zig = zig::require(local_only)?;
    let zigbuild = cargo_tools::require(&ZIGBUILD, local_only)?;
    let deb = cargo_tools::require(&DEB, local_only)?;
    let rpm = cargo_tools::require(&GENERATE_RPM, local_only)?;

    let mut build = cargo();
    build
        .env("PATH", zig.path_env(zigbuild.path_env()?)?)
        .args(["zigbuild", "--locked", "--profile", PROFILE, "-p", PACKAGE]);
    for target in &targets {
        build.args(["--target", target]);
    }
    exec(&mut build)?;

    let output = root().join(OUTPUT);
    if output.exists() {
        fs::remove_dir_all(&output)?;
    }
    fs::create_dir_all(&output)?;
    for target in &targets {
        let mut deb_command = cargo();
        deb_command
            .env("PATH", deb.path_env()?)
            .args([
                "deb",
                "-p",
                PACKAGE,
                "--target",
                target,
                "--profile",
                PROFILE,
            ])
            .args(["--no-build", "--output"])
            .arg(&output);
        let mut rpm_command = cargo();
        rpm_command
            .env("PATH", rpm.path_env()?)
            .args([
                "generate-rpm",
                "-p",
                "crates/sops-mini-cli",
                "--target",
                target,
            ])
            .args(["--profile", PROFILE, "--output"])
            .arg(&output);
        if let Some(version) = &pre {
            deb_command.arg("--deb-version").arg(format!("{version}-1"));
            rpm_command
                .arg("--set-metadata")
                .arg(format!("version = \"{version}\""));
        }
        exec(&mut deb_command)?;
        exec(&mut rpm_command)?;
    }

    let mut packages: Vec<String> = fs::read_dir(&output)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| {
            Path::new(name)
                .extension()
                .is_some_and(|extension| extension == "deb" || extension == "rpm")
        })
        .collect();
    packages.sort();
    let sums = Command::new("sha256sum")
        .args(&packages)
        .current_dir(&output)
        .output()?;
    if !sums.status.success() {
        return Err("sha256sum failed".into());
    }
    fs::write(output.join("SHA256SUMS"), &sums.stdout)?;
    println!("\n{OUTPUT}/:");
    for package in &packages {
        println!("  {package}");
    }
    println!("  SHA256SUMS");
    Ok(())
}

/// A pre-release label: letters, digits and dots, as Debian and RPM versions accept after `~`.
fn check_label(label: &str) -> Result<()> {
    let valid = !label.is_empty()
        && label
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '.');
    if valid {
        Ok(())
    } else {
        Err(format!("--pre {label}: letters, digits and dots only").into())
    }
}

/// `version` of `[workspace.package]` in the workspace `Cargo.toml`.
fn workspace_version() -> Result<String> {
    let manifest = fs::read_to_string(root().join("Cargo.toml"))?;
    manifest
        .lines()
        .skip_while(|line| line.trim() != "[workspace.package]")
        .find_map(|line| {
            line.strip_prefix("version")?
                .trim_start()
                .strip_prefix('=')?
                .trim()
                .strip_prefix('"')?
                .strip_suffix('"')
                .map(str::to_owned)
        })
        .ok_or_else(|| "no version in [workspace.package] of Cargo.toml".into())
}

#[cfg(test)]
#[path = "dist_tests.rs"]
mod tests;
