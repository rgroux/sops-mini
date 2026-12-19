//! `cargo xtask dist`: `.deb` and `.rpm` packages of the command-line tool, for `x86_64` and `aarch64`,
//! in `target/dist/` with their `SHA256SUMS`.
//!
//! The binary is static (musl), cross-built with cargo-zigbuild: the same package installs on
//! Debian 13+ and RHEL 9+ (and its rebuilds), whatever their C library. The packages hold
//! `/usr/bin/sops-mini`, the man page, the bash, zsh and fish completions, the README and the
//! license; their content is set in `[package.metadata.deb]` and `[package.metadata.generate-rpm]` of
//! `crates/sops-mini-cli/Cargo.toml`.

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
    usage: "[--arch x86_64|aarch64] [--local-tools]",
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
        exec(
            cargo()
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
                .arg(&output),
        )?;
        exec(
            cargo()
                .env("PATH", rpm.path_env()?)
                .args([
                    "generate-rpm",
                    "-p",
                    "crates/sops-mini-cli",
                    "--target",
                    target,
                ])
                .args(["--profile", PROFILE, "--output"])
                .arg(&output),
        )?;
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
