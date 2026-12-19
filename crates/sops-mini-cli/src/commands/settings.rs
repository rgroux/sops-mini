//! Recipients and options of a file: from the command line, else from the `.sops.yaml` creation rule
//! that matches the file, else (new files only) the public key of the first age identity found.

use std::path::Path;

use sops_mini::{Options, Recipients, VaultKey};

use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup;
use crate::sops_config::{self, SopsConfig};

/// Whether the recipients may default to the first age identity of the user when neither the
/// command line nor a `.sops.yaml` gives any.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Fallback {
    /// New files (`encrypt`, `edit` of a missing file): yes, with a warning.
    FirstIdentity,
    /// `updatekeys`: no, it would replace the recipients of the file by a guess.
    Refused,
}

/// Recipients and options for `file`.
///
/// `--age` / `--vault-transit` give the recipients; without them, the matching `.sops.yaml` rule
/// gives its keys and its encryption rule; without a `.sops.yaml` (and `fallback` allowing it), the
/// public key of the first age identity (`SOPS_AGE_KEY`, `SOPS_AGE_KEY_FILE`, then
/// `sops/age/keys.txt`), with a warning unless `--quiet`. `--encrypted-regex` /
/// `--unencrypted-regex` win over the rule of `.sops.yaml`. The encryption rule only matters for new
/// files.
pub(super) fn settings_for(
    arguments: &Arguments,
    file: &Path,
    fallback: Fallback,
) -> Result<(Recipients, Options), CliError> {
    let mut options = Options::new().with_allow_mixed_pq(arguments.allow_mixed_pq);
    let recipients = if !(arguments.age.is_empty() && arguments.vault.is_empty()) {
        recipients(&arguments.age, &arguments.vault)?
    } else if let Some((recipient, source)) = default_recipient(arguments, fallback)? {
        if !arguments.quiet {
            eprintln!(
                "warning: no recipient given (--age, --vault-transit or .sops.yaml): encrypting for \
                 the first age key of {source}, {recipient}"
            );
        }
        recipients(&[recipient], &[])?
    } else {
        let config = load_config(arguments)?;
        let rule = config.rule_for(file)?;
        options = with_rule(
            options,
            rule.encrypted_regex.as_deref(),
            rule.unencrypted_regex.as_deref(),
        );
        recipients(&rule.age, &rule.vault)?
    };
    let options = with_rule(
        options,
        arguments.encrypted_regex.as_deref(),
        arguments.unencrypted_regex.as_deref(),
    );
    Ok((recipients, options))
}

fn recipients(age: &[String], vault: &[String]) -> Result<Recipients, CliError> {
    let mut recipients = Recipients::new();
    for recipient in age {
        recipients = recipients.with_age(recipient.clone());
    }
    for uri in vault {
        recipients = recipients.with_vault(VaultKey::from_uri(uri)?);
    }
    Ok(recipients)
}

/// Sets the encryption rule given, if any (at most one of the two is set).
fn with_rule(options: Options, encrypted: Option<&str>, unencrypted: Option<&str>) -> Options {
    match (encrypted, unencrypted) {
        (Some(pattern), _) => options.with_encrypted_regex(pattern),
        (None, Some(pattern)) => options.with_unencrypted_regex(pattern),
        (None, None) => options,
    }
}

/// The first age identity of the user, when `fallback` allows it and no `.sops.yaml` applies (neither
/// `--config` nor a file found from the current directory).
fn default_recipient(
    arguments: &Arguments,
    fallback: Fallback,
) -> Result<Option<(String, String)>, CliError> {
    if fallback == Fallback::Refused || arguments.config.is_some() {
        return Ok(None);
    }
    let current = std::env::current_dir().map_err(|error| CliError::io(Path::new("."), error))?;
    if sops_config::find(&current).is_some() {
        return Ok(None);
    }
    keys_lookup::default_age_recipient()
}

/// `--config`, else `.sops.yaml` searched from the current directory.
fn load_config(arguments: &Arguments) -> Result<SopsConfig, CliError> {
    let path = if let Some(path) = &arguments.config {
        path.clone()
    } else {
        let current =
            std::env::current_dir().map_err(|error| CliError::io(Path::new("."), error))?;
        sops_config::find(&current).ok_or_else(|| {
            CliError::message(
                "no recipient: give --age or --vault-transit, create a .sops.yaml, or an age key \
                 (SOPS_AGE_KEY, SOPS_AGE_KEY_FILE or sops/age/keys.txt)",
            )
        })?
    };
    SopsConfig::load(&path)
}
