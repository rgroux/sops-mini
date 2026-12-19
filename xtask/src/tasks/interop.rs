//! `cargo xtask interop`: the interoperability tests (`#[ignore]`) against the real `sops` binary and
//! an OpenBao / Vault server with a Transit key `transit/keys/sops`: the one of `BAO_ADDR` and
//! `BAO_TOKEN` (or `VAULT_ADDR` and `VAULT_TOKEN`) when they are set, else a temporary OpenBao
//! development server when a `bao` binary is found; without either, the OpenBao / Vault test is
//! skipped.

use std::env;
use std::path::PathBuf;
use std::process::Command;

use super::openbao::{self, DevServer};
use crate::task::{Args, Task};
use crate::util::{Result, cargo, exec};

pub(crate) const TASK: Task = Task {
    name: "interop",
    about: "interoperability tests with the sops binary and OpenBao (BAO_ADDR / BAO_TOKEN, else a temporary bao server)",
    usage: "[--sops PATH] [--bao PATH] (defaults: $SOPS_BIN / $BAO_BIN, else on PATH)",
    run,
};

fn run(args: &Args) -> Result<()> {
    let sops = sops_binary(args).ok_or("no sops binary: give --sops PATH or set SOPS_BIN")?;
    let mut command = cargo();
    command.env("SOPS_BIN", &sops).args([
        "test",
        "--workspace",
        "--all-features",
        "--locked",
        "--",
        "--ignored",
    ]);
    // Kept until the tests are over: dropping it stops the server, whatever the result.
    let mut _server = None;
    if vault_configured() {
        println!("OpenBao / Vault server from BAO_ADDR / BAO_TOKEN (or VAULT_*)");
    } else if let Some(bao) = openbao::binary(args.value("--bao")) {
        let server = DevServer::start(&bao)?;
        command
            .env("BAO_ADDR", &server.address)
            .env("BAO_TOKEN", &server.token);
        _server = Some(server);
    } else {
        println!(
            "warning: no OpenBao server (BAO_ADDR / BAO_TOKEN) and no bao binary (--bao, BAO_BIN, \
             PATH): the OpenBao / Vault interoperability test is skipped"
        );
        command.args(["--skip", "interop_with_vault"]);
    }
    exec(&mut command)
}

/// Adds the interoperability tests (`#[ignore]`) to a test run of `e2e` or `coverage` when a `sops`
/// binary is found (unless `--no-interop`): sets `SOPS_BIN` on the command and returns the arguments
/// to give the test harness, after `--`. The Vault test is skipped without a Vault server, since it
/// would fail.
pub(crate) fn include(command: &mut Command, args: &Args) -> Vec<&'static str> {
    if args.flag("--no-interop") {
        println!("interoperability tests left out (--no-interop)");
        return Vec::new();
    }
    let Some(sops) = sops_binary(args) else {
        println!("no sops binary (--sops, SOPS_BIN, PATH): interoperability tests left out");
        return Vec::new();
    };
    println!("interoperability tests with {}", sops.display());
    command.env("SOPS_BIN", &sops);
    let mut harness = vec!["--include-ignored"];
    if !vault_configured() {
        println!(
            "BAO_ADDR / BAO_TOKEN not set: the OpenBao / Vault interoperability test is left out"
        );
        harness.extend(["--skip", "interop_with_vault"]);
    }
    harness
}

/// The `sops` binary: `--sops PATH`, else `$SOPS_BIN`, else `sops` on `PATH`.
pub(crate) fn sops_binary(args: &Args) -> Option<PathBuf> {
    let name = if cfg!(windows) { "sops.exe" } else { "sops" };
    args.value("--sops")
        .map(PathBuf::from)
        .or_else(|| env::var_os("SOPS_BIN").map(PathBuf::from))
        .or_else(|| {
            env::split_paths(&env::var_os("PATH")?)
                .map(|directory| directory.join(name))
                .find(|candidate| candidate.is_file())
        })
}

/// Whether the OpenBao / Vault interoperability test can run: `BAO_ADDR` and `BAO_TOKEN` are set, or
/// `VAULT_ADDR` and `VAULT_TOKEN`.
pub(crate) fn vault_configured() -> bool {
    let set = |bao: &str, vault: &str| env::var_os(bao).is_some() || env::var_os(vault).is_some();
    set("BAO_ADDR", "VAULT_ADDR") && set("BAO_TOKEN", "VAULT_TOKEN")
}
