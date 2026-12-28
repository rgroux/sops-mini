//! Reading and writing files: standard input, in-place atomic writes, private temporary files.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use zeroize::Zeroizing;

use crate::error::CliError;

/// `-` stands for standard input.
pub(super) fn is_stdin(path: &Path) -> bool {
    path.as_os_str() == "-"
}

/// Reads the input file, or standard input for `-`.
pub(super) fn read_input(path: &Path) -> Result<Zeroizing<String>, CliError> {
    let mut text = Zeroizing::new(String::new());
    if is_stdin(path) {
        io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| CliError::io(path, error))?;
    } else {
        *text = fs::read_to_string(path).map_err(|error| CliError::io(path, error))?;
    }
    Ok(text)
}

/// Reads the input file, or standard input for `-`, as bytes (binary files).
pub(super) fn read_input_bytes(path: &Path) -> Result<Zeroizing<Vec<u8>>, CliError> {
    let mut content = Zeroizing::new(Vec::new());
    if is_stdin(path) {
        io::stdin()
            .read_to_end(&mut content)
            .map_err(|error| CliError::io(path, error))?;
    } else {
        *content = fs::read(path).map_err(|error| CliError::io(path, error))?;
    }
    Ok(content)
}

/// Writes the result in place (`-i`) or to standard output.
pub(super) fn write_output(path: &Path, in_place: bool, content: &[u8]) -> Result<(), CliError> {
    if in_place && !is_stdin(path) {
        write_atomically(path, content)
    } else {
        io::stdout()
            .write_all(content)
            .map_err(|error| CliError::io(Path::new("<stdout>"), error))
    }
}

/// Writes `content` to `path` through a temporary file in the same directory and a rename, so that the
/// file is never left half-written. The permissions of an existing file are kept; a new file is
/// readable by its owner only.
///
/// The temporary file has an unpredictable name and is created exclusively (`O_EXCL`): a file or a
/// symbolic link planted at that name makes the write fail instead of being followed. Its permissions
/// are set before any content is written.
pub(super) fn write_atomically(path: &Path, content: &[u8]) -> Result<(), CliError> {
    let name = path
        .file_name()
        .ok_or_else(|| CliError::message(format!("{}: not a file name", path.display())))?
        .to_string_lossy()
        .into_owned();
    let error = |source| CliError::io(path, source);
    let (temporary, mut file) = create_exclusive(path, &name).map_err(error)?;
    let written = (|| {
        match fs::metadata(path) {
            Ok(metadata) => fs::set_permissions(&temporary, metadata.permissions())?,
            Err(_) => restrict_to_owner(&temporary)?,
        }
        file.write_all(content)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    written.map_err(error)
}

/// Creates a new temporary file next to `path`, never reusing or following an existing one.
fn create_exclusive(path: &Path, name: &str) -> io::Result<(PathBuf, fs::File)> {
    for attempt in 0..16_u32 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        let candidate = path.with_file_name(format!(
            ".{name}.{}-{nanos}-{attempt}.sops-mini.tmp",
            std::process::id()
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(file) => return Ok((candidate, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no free temporary file name",
    ))
}

/// Makes a file readable and writable by its owner only.
#[cfg(unix)]
pub(super) fn restrict_to_owner(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
pub(super) fn restrict_to_owner(_path: &Path) -> io::Result<()> {
    Ok(())
}

/// A clear file for the editor, in a directory readable by the owner only. Overwritten with zeros
/// and removed when dropped.
pub(super) struct PrivateTempFile {
    directory: PathBuf,
    pub(super) path: PathBuf,
}

impl PrivateTempFile {
    /// Creates the file with `content`; `file_name` keeps the extension for the editor.
    pub(super) fn create(file_name: &str, content: &[u8]) -> Result<Self, CliError> {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        let directory =
            std::env::temp_dir().join(format!("sops-mini-{}-{nanos}", std::process::id()));
        create_private_dir(&directory, false).map_err(|error| CliError::io(&directory, error))?;
        let path = directory.join(file_name);
        let file = Self { directory, path };
        fs::write(&file.path, content).map_err(|error| CliError::io(&file.path, error))?;
        Ok(file)
    }

    pub(super) fn read(&self) -> Result<Zeroizing<Vec<u8>>, CliError> {
        fs::read(&self.path)
            .map(Zeroizing::new)
            .map_err(|error| CliError::io(&self.path, error))
    }
}

impl Drop for PrivateTempFile {
    fn drop(&mut self) {
        // Best effort: the clear content is overwritten before the file is removed.
        if let Ok(metadata) = fs::metadata(&self.path)
            && let Ok(length) = usize::try_from(metadata.len())
        {
            let _ = fs::write(&self.path, vec![0_u8; length]);
        }
        let _ = fs::remove_dir_all(&self.directory);
    }
}

/// Creates a directory for its owner only; with `recursive`, its missing parents too, and an existing
/// directory is left as it is instead of being an error.
#[cfg(unix)]
pub(super) fn create_private_dir(path: &Path, recursive: bool) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt as _;
    fs::DirBuilder::new()
        .recursive(recursive)
        .mode(0o700)
        .create(path)
}

#[cfg(not(unix))]
pub(super) fn create_private_dir(path: &Path, recursive: bool) -> io::Result<()> {
    fs::DirBuilder::new().recursive(recursive).create(path)
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
