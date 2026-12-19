//! Helpers shared by the tasks: the workspace root and the commands they start.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Workspace root: the parent of the xtask crate. Cargo sets `CARGO_MANIFEST_DIR` when it runs xtask
/// (the `cargo xtask` alias is a `cargo run`); outside cargo, the current directory.
pub(crate) fn root() -> PathBuf {
    env::var_os("CARGO_MANIFEST_DIR")
        .and_then(|manifest| Path::new(&manifest).parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `cargo`, run from the workspace root. The cargo that started xtask (`CARGO`), so that the active
/// rustup toolchain is honoured.
pub(crate) fn cargo() -> Command {
    let mut command = Command::new(env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.current_dir(root());
    command
}

/// `PATH` with `directory` first.
pub(crate) fn path_with(directory: &Path) -> Result<OsString> {
    let path = env::var_os("PATH").unwrap_or_default();
    Ok(env::join_paths(
        std::iter::once(directory.to_path_buf()).chain(env::split_paths(&path)),
    )?)
}

/// Whether the command runs successfully (output hidden).
pub(crate) fn succeeds(command: &mut Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Runs the command, echoing it first; a non-zero exit status is an error.
pub(crate) fn exec(command: &mut Command) -> Result<()> {
    let program = command.get_program().display().to_string();
    let arguments: Vec<String> = command
        .get_args()
        .map(|argument| argument.display().to_string())
        .collect();
    eprintln!("→ {program} {}", arguments.join(" "));
    let status = command.status()?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{program} failed ({status})").into())
    }
}
