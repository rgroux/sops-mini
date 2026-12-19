//! Zig, the C compiler and linker cargo-zigbuild drives for the musl targets of `dist`: the system's
//! `zig` when one is on `PATH`, else a pinned Zig in `.tools/zig/<version>/`, downloaded on first use
//! from the official Zig distribution on the Python package index (the `ziglang` wheel, a zip
//! archive) and checked against its SHA-256. xtask has no HTTP client: `python3`, standard library
//! only, downloads, checks and unpacks it. Nothing is written outside the repository.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use super::cargo_tools::{Source, TOOLS_DIR};
use crate::util::{Result, root};

/// Zig version installed into `.tools/` (a newer or older one on the system is accepted).
pub(crate) const VERSION: &str = "0.17.1";

/// A `ziglang` wheel of [`VERSION`] for one system.
struct Wheel {
    os: &'static str,
    arch: &'static str,
    url: &'static str,
    sha256: &'static str,
}

const WHEELS: &[Wheel] = &[
    Wheel {
        os: "linux",
        arch: "x86_64",
        url: "https://files.pythonhosted.org/packages/59/e3/2a34676370a11c36b7cd04ffb2439c1089c0530cf4b01408c77cf7f8d9c3/ziglang-0.17.1-py3-none-manylinux_2_12_x86_64.manylinux2010_x86_64.musllinux_1_1_x86_64.whl",
        sha256: "ea6cc5d87b033cf0aedfbc8f9549a908cae6c50ac31f1698188fa48a74524b54",
    },
    Wheel {
        os: "linux",
        arch: "aarch64",
        url: "https://files.pythonhosted.org/packages/91/72/bb7c4f098ba3e535fa2ebefd9f26327ba63fb0672562959255cb5dd37aff/ziglang-0.17.1-py3-none-manylinux_2_17_aarch64.manylinux2014_aarch64.musllinux_1_1_aarch64.whl",
        sha256: "b7c5f02fccd40f89b999ee16a1f5ddced56e6182370f8affe494bcf8a28cf07e",
    },
    Wheel {
        os: "macos",
        arch: "aarch64",
        url: "https://files.pythonhosted.org/packages/ea/e1/4a9a97324fcf2d292c14a2e0121ea0df86c01d0c307ea24fa35aebaccd15/ziglang-0.17.1-py3-none-macosx_13_0_arm64.whl",
        sha256: "09953b6af7f64168b915180a42774f520f92d86ef6331b28e33915c7e1f0bb23",
    },
    Wheel {
        os: "macos",
        arch: "x86_64",
        url: "https://files.pythonhosted.org/packages/17/f6/f4dfc8cf0e510980fda251a8edf99823b9446f5d7a2a6a24801e55e09c28/ziglang-0.17.1-py3-none-macosx_13_0_x86_64.whl",
        sha256: "4e0b4b9c02b8d0d220e9948010f860b62ff11d96abb39762eca5fa2ef3f7bc97",
    },
];

/// Downloads the wheel (argument 1), checks its SHA-256 (argument 2) and unpacks its `ziglang/`
/// directory as the directory of argument 3, through a `.part` directory: an interrupted run leaves
/// no half-installed Zig.
const FETCH: &str = r#"
import hashlib, os, shutil, sys, urllib.request, zipfile
url, sha256, destination = sys.argv[1:4]
partial = destination + ".part"
shutil.rmtree(partial, ignore_errors=True)
os.makedirs(partial)
wheel = os.path.join(partial, "ziglang.whl")
with urllib.request.urlopen(url, timeout=60) as response, open(wheel, "wb") as output:
    shutil.copyfileobj(response, output, 1 << 20)
digest = hashlib.sha256()
with open(wheel, "rb") as data:
    for chunk in iter(lambda: data.read(1 << 20), b""):
        digest.update(chunk)
if digest.hexdigest() != sha256:
    shutil.rmtree(partial)
    sys.exit("SHA-256 mismatch: expected " + sha256 + ", got " + digest.hexdigest())
with zipfile.ZipFile(wheel) as archive:
    for member in archive.infolist():
        if member.filename.startswith("ziglang/"):
            path = archive.extract(member, partial)
            mode = member.external_attr >> 16
            if mode:
                os.chmod(path, mode & 0o777)
os.remove(wheel)
shutil.rmtree(destination, ignore_errors=True)
os.rename(os.path.join(partial, "ziglang"), destination)
shutil.rmtree(partial)
"#;

/// Hint when the download cannot run.
const NEEDS_PYTHON: &str =
    "Zig is downloaded with python3 (standard library only); or install Zig (`zig` on PATH)";

/// Zig found (or installed).
pub(crate) struct Zig {
    pub(crate) source: Source,
    pub(crate) version: String,
    /// Directory of the `zig` of `.tools/`; `None` for the system's.
    dir: Option<PathBuf>,
}

impl Zig {
    /// Where Zig was found, with its version: `0.17.1 system`.
    pub(crate) fn describe(&self) -> String {
        let source = match self.source {
            Source::System => "system",
            Source::Workspace => "workspace (.tools/)",
            Source::Installed => "installed now (.tools/)",
        };
        format!("{} {source}", self.version)
    }

    /// `path` with the directory of the `zig` of `.tools/` first, where cargo-zigbuild looks for it.
    pub(crate) fn path_env(&self, path: OsString) -> Result<OsString> {
        match &self.dir {
            None => Ok(path),
            Some(dir) => Ok(env::join_paths(
                std::iter::once(dir.clone()).chain(env::split_paths(&path)),
            )?),
        }
    }
}

/// Finds Zig, installing it when missing, and says where it comes from.
pub(crate) fn require(local_only: bool) -> Result<Zig> {
    let zig = find(local_only)?;
    println!("✔ zig: {}", zig.describe());
    Ok(zig)
}

/// The system's `zig` (unless `local_only`), else the one of `.tools/`, else installs it there.
pub(crate) fn find(local_only: bool) -> Result<Zig> {
    if !local_only && let Some(version) = version_of(&PathBuf::from("zig")) {
        return Ok(Zig {
            source: Source::System,
            version,
            dir: None,
        });
    }
    let dir = root().join(TOOLS_DIR).join("zig").join(VERSION);
    let found = |source, version| Zig {
        source,
        version,
        dir: Some(dir.clone()),
    };
    if let Some(version) = version_of(&dir.join("zig")) {
        return Ok(found(Source::Workspace, version));
    }
    let wheel = WHEELS
        .iter()
        .find(|wheel| wheel.os == env::consts::OS && wheel.arch == env::consts::ARCH)
        .ok_or_else(|| {
            format!(
                "no pinned Zig for {}-{}: install Zig (`zig` on PATH)",
                env::consts::OS,
                env::consts::ARCH
            )
        })?;
    println!("… downloading Zig {VERSION} (about 100 MB) into {TOOLS_DIR}/zig/");
    // Not `exec`: it would echo the whole script.
    let status = Command::new("python3")
        .args(["-I", "-c", FETCH, wheel.url, wheel.sha256])
        .arg(&dir)
        .status()
        .map_err(|error| format!("python3: {error}: {NEEDS_PYTHON}"))?;
    if !status.success() {
        return Err(format!("downloading Zig failed ({status}): {NEEDS_PYTHON}").into());
    }
    let version = version_of(&dir.join("zig")).ok_or("the downloaded zig does not run")?;
    Ok(found(Source::Installed, version))
}

/// `zig version`, if that program runs.
fn version_of(zig: &PathBuf) -> Option<String> {
    let output = Command::new(zig)
        .arg("version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .filter(|version| !version.is_empty())
}
