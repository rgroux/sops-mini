//! The commands, and what they share: the format of the file, the switch between binary files (any
//! bytes) and text documents, and how recipients are shown.

mod decrypt;
mod edit;
mod encrypt;
mod files;
mod keygen;
mod recipients;
mod set;
mod settings;
mod targets;
mod updatekeys;

use std::path::Path;

use sops_mini::{Format, Identities, Options, Recipients, detect_format};
use zeroize::Zeroizing;

use crate::args::{Arguments, CommandName};
use crate::error::CliError;

/// Runs a command.
pub(crate) fn run(arguments: &Arguments) -> Result<(), CliError> {
    match arguments.command {
        CommandName::Encrypt => encrypt::run(arguments),
        CommandName::Decrypt => decrypt::run(arguments),
        CommandName::Edit => edit::run(arguments),
        CommandName::Keygen => keygen::run(arguments),
        CommandName::UpdateKeys => updatekeys::run(arguments),
        CommandName::Recipients => recipients::run(arguments),
        CommandName::Set | CommandName::Unset => set::run(arguments),
    }
}

/// Format of the file: `--input-type`, else its name. `--output-type` must be the same.
fn format_of(arguments: &Arguments) -> Result<Format, CliError> {
    let format = match &arguments.input_type {
        Some(name) => name.parse::<Format>()?,
        None if files::is_stdin(&arguments.file) => {
            return Err(CliError::message(
                "--input-type is needed to read standard input",
            ));
        }
        None => detect_format(&arguments.file)?,
    };
    if let Some(name) = &arguments.output_type
        && name.parse::<Format>()? != format
    {
        return Err(CliError::message(
            "converting between formats is not supported",
        ));
    }
    Ok(format)
}

// A binary file holds any bytes; the other formats are UTF-8 text. The three functions below are the
// only places that tell them apart.

/// Encrypts a clear content read from `file`.
fn encrypt_content(
    content: &[u8],
    format: Format,
    file: &Path,
    (recipients, options): (&Recipients, &Options),
    identities: &Identities,
) -> Result<String, CliError> {
    Ok(if format == Format::Binary {
        sops_mini::encrypt_binary(content, recipients, identities, options)?
    } else {
        sops_mini::encrypt(
            text(content, file)?,
            format,
            recipients,
            identities,
            options,
        )?
    })
}

/// Decrypts a file.
fn decrypt_content(
    encrypted: &str,
    format: Format,
    identities: &Identities,
) -> Result<Zeroizing<Vec<u8>>, CliError> {
    Ok(Zeroizing::new(if format == Format::Binary {
        sops_mini::decrypt_binary(encrypted, identities)?
    } else {
        sops_mini::decrypt(encrypted, format, identities)?.into_bytes()
    }))
}

/// Encrypts new content with the data key and recipients of an existing file.
fn reencrypt_content(
    existing: &str,
    content: &[u8],
    format: Format,
    file: &Path,
    identities: &Identities,
) -> Result<String, CliError> {
    Ok(if format == Format::Binary {
        sops_mini::reencrypt_binary(existing, content, identities)?
    } else {
        sops_mini::reencrypt(existing, text(content, file)?, format, identities)?
    })
}

fn text<'a>(content: &'a [u8], file: &Path) -> Result<&'a str, CliError> {
    std::str::from_utf8(content)
        .map_err(|_| CliError::message(format!("{}: not UTF-8 text", file.display())))
}

/// Recipients as shown to the user: age keys, then Vault keys as their URI.
fn recipient_names(recipients: &Recipients) -> Vec<String> {
    let vault = recipients.vault().iter().map(|key| {
        format!(
            "{}/v1/{}/keys/{}",
            key.address().trim_end_matches('/'),
            key.engine_path(),
            key.key_name()
        )
    });
    recipients.age().iter().cloned().chain(vault).collect()
}
