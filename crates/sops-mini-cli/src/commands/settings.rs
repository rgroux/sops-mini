//! Recipients and options of a file: from the command line, else from the `.sops.yaml` creation rule
//! that matches the file.

use std::path::Path;

use sops_mini::{Options, Recipients, VaultKey};

use crate::args::Arguments;
use crate::error::CliError;
use crate::sops_config::{self, SopsConfig};

/// Recipients and options for `file`.
///
/// `--age` / `--vault-transit` give the recipients; without them, the matching `.sops.yaml` rule
/// gives its keys and its encryption rule. `--encrypted-regex` / `--unencrypted-regex` win over the
/// rule of `.sops.yaml`. The encryption rule only matters for new files.
pub(super) fn settings_for(
    arguments: &Arguments,
    file: &Path,
) -> Result<(Recipients, Options), CliError> {
    let mut options = Options::new().with_allow_mixed_pq(arguments.allow_mixed_pq);
    let recipients = if arguments.age.is_empty() && arguments.vault.is_empty() {
        let config = load_config(arguments)?;
        let rule = config.rule_for(file)?;
        options = with_rule(
            options,
            rule.encrypted_regex.as_deref(),
            rule.unencrypted_regex.as_deref(),
        );
        recipients(&rule.age, &rule.vault)?
    } else {
        recipients(&arguments.age, &arguments.vault)?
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

/// `--config`, else `.sops.yaml` searched from the current directory.
fn load_config(arguments: &Arguments) -> Result<SopsConfig, CliError> {
    let path = if let Some(path) = &arguments.config {
        path.clone()
    } else {
        let current =
            std::env::current_dir().map_err(|error| CliError::io(Path::new("."), error))?;
        sops_config::find(&current).ok_or_else(|| {
            CliError::message("no recipient: give --age or --vault-transit, or create a .sops.yaml")
        })?
    };
    SopsConfig::load(&path)
}
