//! Cargo subcommands the tasks run (cargo-deny, cargo-llvm-cov, cargo-fuzz, the packaging tools of `dist`): the system's when it is recent enough,
//! else the one installed into `.tools/cargo` with `cargo install`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::util::{Result, cargo, exec, path_with, root};

/// Where missing tools are installed, relative to the workspace root (git-ignored).
pub(crate) const TOOLS_DIR: &str = ".tools";

/// A cargo subcommand and the version xtask installs (a newer one on the system is accepted).
pub(crate) struct CargoTool {
    /// The binary (`cargo-<subcommand>`).
    pub(crate) name: &'static str,
    /// The crate that installs it.
    pub(crate) package: &'static str,
    pub(crate) version: &'static str,
    /// Tasks that need it, shown by `cargo xtask tools`.
    pub(crate) used_by: &'static str,
}

pub(crate) const DENY: CargoTool = CargoTool {
    name: "cargo-deny",
    package: "cargo-deny",
    version: "0.22.3",
    used_by: "deny",
};

pub(crate) const LLVM_COV: CargoTool = CargoTool {
    name: "cargo-llvm-cov",
    package: "cargo-llvm-cov",
    version: "0.9.4",
    used_by: "coverage",
};

/// Its version of libFuzzer comes with the `libfuzzer-sys` crate, compiled with the targets.
pub(crate) const FUZZ: CargoTool = CargoTool {
    name: "cargo-fuzz",
    package: "cargo-fuzz",
    version: "0.13.2",
    used_by: "fuzz",
};

/// `cargo upgrade`, to find the dependencies of the manifests that have a newer version.
pub(crate) const UPGRADE: CargoTool = CargoTool {
    name: "cargo-upgrade",
    package: "cargo-edit",
    version: "0.13.14",
    used_by: "outdated",
};

/// Cross-builds the static musl binaries with Zig as linker (no container, no cross toolchain).
pub(crate) const ZIGBUILD: CargoTool = CargoTool {
    name: "cargo-zigbuild",
    package: "cargo-zigbuild",
    version: "0.25.1",
    used_by: "dist",
};

pub(crate) const DEB: CargoTool = CargoTool {
    name: "cargo-deb",
    package: "cargo-deb",
    version: "3.8.0",
    used_by: "dist",
};

pub(crate) const GENERATE_RPM: CargoTool = CargoTool {
    name: "cargo-generate-rpm",
    package: "cargo-generate-rpm",
    version: "0.21.1",
    used_by: "dist",
};

/// Where a tool came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Source {
    System,
    /// Already in `.tools/`.
    Workspace,
    /// Installed into `.tools/` by this run.
    Installed,
}

/// A tool found (or installed).
pub(crate) struct Found {
    pub(crate) source: Source,
    pub(crate) version: String,
    /// The local `bin` directory.
    bin_dir: PathBuf,
}

impl Found {
    /// Where the tool was found, with its version: `0.22.3 system`.
    pub(crate) fn describe(&self) -> String {
        let source = match self.source {
            Source::System => "system",
            Source::Workspace => "workspace (.tools/)",
            Source::Installed => "installed now (.tools/)",
        };
        format!("{} {source}", self.version)
    }

    /// The program to run.
    pub(crate) fn program(&self, tool: &CargoTool) -> PathBuf {
        if self.source == Source::System {
            PathBuf::from(tool.name)
        } else {
            self.bin_dir.join(tool.name)
        }
    }

    /// `PATH` for `cargo <subcommand>`: cargo looks subcommands up on `PATH`, so a tool of `.tools/`
    /// goes first.
    pub(crate) fn path_env(&self) -> Result<OsString> {
        if self.source == Source::System {
            Ok(std::env::var_os("PATH").unwrap_or_default())
        } else {
            path_with(&self.bin_dir)
        }
    }
}

/// Finds the tool, installing it when missing, and says where it comes from.
pub(crate) fn require(tool: &CargoTool, local_only: bool) -> Result<Found> {
    let found = find(tool, local_only)?;
    println!("✔ {}: {}", tool.name, found.describe());
    Ok(found)
}

/// The system's tool if it is at least the pinned version (unless `local_only`), else the one of
/// `.tools/`, else installs it there.
pub(crate) fn find(tool: &CargoTool, local_only: bool) -> Result<Found> {
    let install_root = root().join(TOOLS_DIR).join("cargo");
    let bin_dir = install_root.join("bin");
    let found = |source, version| Found {
        source,
        version,
        bin_dir: bin_dir.clone(),
    };
    if !local_only
        && let Some(version) = version_of(tool.name, None)
        && at_least(&version, tool.version)
    {
        return Ok(found(Source::System, version));
    }
    if let Some(version) = version_of(tool.name, Some(&bin_dir)) {
        return Ok(found(Source::Workspace, version));
    }
    println!(
        "… installing {} {} into {TOOLS_DIR}/",
        tool.name, tool.version
    );
    exec(
        cargo()
            .args(["install", "--locked", "--quiet", "--version", tool.version])
            .arg("--root")
            .arg(&install_root)
            .arg(tool.package),
    )?;
    Ok(found(Source::Installed, tool.version.to_owned()))
}

/// Version of a cargo tool: `cargo <subcommand> --version` (cargo-llvm-cov refuses to run without its
/// subcommand), else `<binary> --version`. With `local_bin`, only a binary of that directory counts.
fn version_of(name: &str, local_bin: Option<&Path>) -> Option<String> {
    let binary = match local_bin {
        Some(directory) if !directory.join(name).is_file() => return None,
        Some(directory) => directory.join(name),
        None => PathBuf::from(name),
    };
    let mut via_cargo = cargo();
    via_cargo.args([name.strip_prefix("cargo-").unwrap_or(name), "--version"]);
    if let Some(path) = local_bin.and_then(|directory| path_with(directory).ok()) {
        via_cargo.env("PATH", path);
    }
    let mut direct = Command::new(binary);
    direct.arg("--version");
    [via_cargo, direct].into_iter().find_map(|mut command| {
        let output = command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| parse_version(&String::from_utf8_lossy(&output.stdout)))
            .flatten()
    })
}

/// First `x.y.z` of the text (`cargo-deny 0.20.2`, `cargo-llvm-cov 0.9.4`, `3.8.0`).
pub(crate) fn parse_version(text: &str) -> Option<String> {
    text.split(|character: char| !(character.is_ascii_digit() || character == '.'))
        .find(|word| triple(word).is_some())
        .map(str::to_owned)
}

fn triple(version: &str) -> Option<(u64, u64, u64)> {
    let mut numbers = version.split('.').map(|number| number.parse::<u64>().ok());
    let triple = (numbers.next()??, numbers.next()??, numbers.next()??);
    numbers.next().is_none().then_some(triple)
}

/// Whether version `have` is at least `wanted`; an unreadable version is not enough.
pub(crate) fn at_least(have: &str, wanted: &str) -> bool {
    matches!((triple(have), triple(wanted)), (Some(have), Some(wanted)) if have >= wanted)
}

#[cfg(test)]
#[path = "cargo_tools_tests.rs"]
mod tests;
