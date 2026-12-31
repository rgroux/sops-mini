//! `sops-mini keygen`: creates an age key and shows it, or adds it at the end of a key file (`--save`,
//! or a file given), readable by its owner only. The keys already in the file are never changed.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use age::secrecy::ExposeSecret as _;
use zeroize::Zeroizing;

use super::files::{create_private_dir, is_stdin, restrict_to_owner};
use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup::default_key_file;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    match key_file(arguments)? {
        Some(path) => save(&path, arguments),
        None => show(arguments),
    }
}

/// Shows the whole key on standard output, in the layout of a key file. Nothing is written elsewhere.
fn show(arguments: &Arguments) -> Result<(), CliError> {
    let (secret, public) = generate(arguments.classic);
    print(&entry(None, &secret, &public))?;
    if !arguments.quiet {
        eprintln!(
            "warning: this key is not saved, keep it yourself (`sops-mini keygen --save` creates a \
             key in your key file)"
        );
    }
    Ok(())
}

/// Adds the key at the end of the file and shows its public key only.
fn save(path: &Path, arguments: &Arguments) -> Result<(), CliError> {
    let error = |source| CliError::io(path, source);
    // Checked before anything is written or any permission is changed: this may be any file.
    let existing = read_key_file(path)?;
    if existing.is_some() {
        if let Some(mode) = make_private(path).map_err(error)?
            && !arguments.quiet
        {
            eprintln!(
                "warning: {}: permissions changed from {mode:04o} to 0600",
                path.display()
            );
        }
    } else if let Some(directory) = path.parent().filter(|path| !path.as_os_str().is_empty()) {
        create_private_dir(directory, true).map_err(|error| CliError::io(directory, error))?;
    }

    let (secret, public) = generate(arguments.classic);
    let entry = entry(existing.as_deref().map(String::as_str), &secret, &public);
    let length = existing.as_ref().map(|text| text.len());
    append(path, length, entry.as_bytes()).map_err(error)?;

    if !arguments.quiet {
        eprintln!("age key added to {}", path.display());
    }
    print(&format!("{public}\n"))
}

fn print(text: &str) -> Result<(), CliError> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(|error| CliError::io(Path::new("<stdout>"), error))
}

/// The file to write: the one given (with or without `--save`), else with `--save` the key file of the
/// user, always read by the other commands. `None`: the key is only shown.
fn key_file(arguments: &Arguments) -> Result<Option<PathBuf>, CliError> {
    let given = &arguments.file;
    if is_stdin(given) {
        return Err(CliError::message(
            "`-` is not a key file: without FILE, keygen shows the key on standard output",
        ));
    }
    if !given.as_os_str().is_empty() {
        return Ok(Some(given.clone()));
    }
    if !arguments.save {
        return Ok(None);
    }
    default_key_file().map(Some).ok_or_else(|| {
        CliError::message("no user configuration directory: give the key file to write")
    })
}

/// Content of an existing key file, `None` when there is no file. A file holding anything but age
/// keys and comments is refused: a secret key must not end up in, say, a document to be shared.
fn read_key_file(path: &Path) -> Result<Option<Zeroizing<String>>, CliError> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => {
            return Err(CliError::message(format!(
                "{}: not a regular file",
                path.display()
            )));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(CliError::io(path, error)),
    }
    let text = Zeroizing::new(fs::read_to_string(path).map_err(|error| CliError::io(path, error))?);
    let only_keys = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .flat_map(str::split_whitespace)
        .all(|word| word.starts_with("AGE-"));
    if !only_keys {
        return Err(CliError::message(format!(
            "{}: not an age key file, nothing written",
            path.display()
        )));
    }
    Ok(Some(text))
}

/// A new key pair: the secret key and its public key.
fn generate(classic: bool) -> (Zeroizing<String>, String) {
    let (secret, public) = if classic {
        #[expect(
            deprecated,
            reason = "classic keys are not safe against quantum computers: only on request, for \
                      files whose other recipients are classic"
        )]
        let identity = age::x25519::Identity::generate();
        (identity.to_string(), identity.to_public().to_string())
    } else {
        let identity = age::pq::Identity::generate();
        (identity.to_string(), identity.to_public().to_string())
    };
    (Zeroizing::new(secret.expose_secret().to_owned()), public)
}

/// The text to add after `existing`, in the layout of `age-keygen`: an empty line separates it from
/// the keys before it, also when the last line of the file has no final new line.
fn entry(existing: Option<&str>, secret: &str, public: &str) -> Zeroizing<String> {
    let separator = match existing {
        None | Some("") => "",
        Some(text) if text.ends_with('\n') => "\n",
        Some(_) => "\n\n",
    };
    Zeroizing::new(format!("{separator}# public key: {public}\n{secret}\n"))
}

/// Adds `entry` at the end of the file, of `length` bytes, or creates it (`None`). A write that fails
/// half-way is undone: a truncated key would make the whole file unusable.
fn append(path: &Path, length: Option<usize>, entry: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .append(true)
        .create_new(length.is_none())
        .open(path)?;
    let written = (|| {
        if length.is_none() {
            restrict_to_owner(path)?;
        }
        file.write_all(entry)?;
        file.sync_all()
    })();
    if written.is_err() {
        let _ = match length {
            Some(length) => file.set_len(length as u64),
            None => fs::remove_file(path),
        };
    }
    written
}

/// Gives the file the mode `0600` if it has another one, which is returned.
#[cfg(unix)]
fn make_private(path: &Path) -> io::Result<Option<u32>> {
    use std::os::unix::fs::PermissionsExt as _;
    let mode = fs::metadata(path)?.permissions().mode() & 0o7777;
    if mode == 0o600 {
        return Ok(None);
    }
    restrict_to_owner(path)?;
    Ok(Some(mode))
}

#[cfg(not(unix))]
fn make_private(_path: &Path) -> io::Result<Option<u32>> {
    Ok(None)
}

#[cfg(test)]
#[path = "keygen_tests.rs"]
mod tests;
