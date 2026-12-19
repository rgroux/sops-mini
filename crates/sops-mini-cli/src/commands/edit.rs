//! `sops-mini edit`: decrypts to a private temporary file, opens the editor, encrypts the result back
//! with the same data key. A missing file is created, for the recipients of the command line or
//! `.sops.yaml`.

use std::path::Path;
use std::process::Command;

use zeroize::Zeroizing;

use super::files::{PrivateTempFile, write_atomically};
use super::settings::{Fallback, settings_for};
use super::{decrypt_content, encrypt_content, format_of, reencrypt_content};
use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let format = format_of(arguments)?;
    let path = &arguments.file;
    let identities = keys_lookup::identities()?;
    let existing = if path.exists() {
        Some(std::fs::read_to_string(path).map_err(|error| CliError::io(path, error))?)
    } else {
        None
    };
    let clear = match &existing {
        Some(file) => decrypt_content(file, format, &identities)?,
        None => Zeroizing::new(Vec::new()),
    };

    let file_name = path.file_name().map_or_else(
        || format!("file.{}", format.name()),
        |name| name.to_string_lossy().into_owned(),
    );
    let temporary = PrivateTempFile::create(&file_name, &clear)?;
    run_editor(&temporary.path)?;
    let edited = temporary.read()?;

    let output = match &existing {
        Some(_) if *edited == *clear => {
            eprintln!("{}: file has not changed", path.display());
            return Ok(());
        }
        Some(file) => reencrypt_content(file, &edited, format, path, &identities)?,
        None if edited.trim_ascii().is_empty() => {
            eprintln!("{}: empty file, not created", path.display());
            return Ok(());
        }
        None => {
            let (recipients, options) = settings_for(arguments, path, Fallback::FirstIdentity)?;
            encrypt_content(&edited, format, path, (&recipients, &options), &identities)?
        }
    };
    write_atomically(path, output.as_bytes())
}

/// Runs `$SOPS_EDITOR`, else `$EDITOR`, else `vi`; the variable may hold arguments (`code --wait`).
fn run_editor(file: &Path) -> Result<(), CliError> {
    let editor = std::env::var("SOPS_EDITOR")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| "vi".to_owned());
    let mut words = editor.split_whitespace();
    let program = words
        .next()
        .ok_or_else(|| CliError::message("the editor variable is empty"))?;
    let status = Command::new(program)
        .args(words)
        .arg(file)
        .status()
        .map_err(|error| {
            CliError::message(format!("cannot run the editor `{program}`: {error}"))
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(CliError::message(format!(
            "the editor `{program}` failed ({status})"
        )))
    }
}
