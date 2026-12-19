//! `llvm-cov` and `llvm-profdata` for the coverage, of the LLVM version of rustc (their data formats
//! follow it): `LLVM_COV` / `LLVM_PROFDATA` when set, else the `llvm-tools` component of rustup
//! (added when missing).

use std::env;
use std::path::PathBuf;
use std::process::Command;

use super::components;
use crate::util::Result;

/// Paths to give cargo-llvm-cov, when they do not come from the rustup component (which it finds
/// itself).
pub(crate) struct LlvmTools {
    pub(crate) cov: PathBuf,
    pub(crate) profdata: PathBuf,
}

/// Finds the LLVM tools of the coverage, adding the rustup component when needed.
pub(crate) fn resolve() -> Result<Option<LlvmTools>> {
    if let (Some(cov), Some(profdata)) = (env::var_os("LLVM_COV"), env::var_os("LLVM_PROFDATA")) {
        println!("✔ llvm-cov, llvm-profdata: LLVM_COV, LLVM_PROFDATA");
        return Ok(Some(LlvmTools {
            cov: cov.into(),
            profdata: profdata.into(),
        }));
    }
    if installed() {
        println!("✔ llvm-tools: rustup component");
        return Ok(None);
    }
    println!("… adding the llvm-tools component of rustup");
    if components::add("llvm-tools") && installed() {
        return Ok(None);
    }
    Err("no llvm-cov / llvm-profdata: run `rustup component add llvm-tools`, or set LLVM_COV and LLVM_PROFDATA".into())
}

/// Whether the `llvm-tools` component of the active toolchain is installed: `llvm-cov` in
/// `<sysroot>/lib/rustlib/<host>/bin`.
pub(crate) fn installed() -> bool {
    let output = |arguments: &[&str]| {
        Command::new("rustc")
            .args(arguments)
            .output()
            .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
            .unwrap_or_default()
    };
    let version = output(&["-vV"]);
    let Some(host) = version.lines().find_map(|line| line.strip_prefix("host:")) else {
        return false;
    };
    PathBuf::from(output(&["--print", "sysroot"]).trim())
        .join("lib/rustlib")
        .join(host.trim())
        .join("bin/llvm-cov")
        .is_file()
}
