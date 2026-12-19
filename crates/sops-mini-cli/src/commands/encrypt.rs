//! `sops-mini encrypt`: encrypts a clear file for the recipients of the command line or `.sops.yaml`.

use super::files::{read_input_bytes, write_output};
use super::settings::{Fallback, settings_for};
use super::{encrypt_content, format_of};
use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let format = format_of(arguments)?;
    let content = read_input_bytes(&arguments.file)?;
    let (recipients, options) = settings_for(arguments, &arguments.file, Fallback::FirstIdentity)?;
    // Identities only matter for a Vault token.
    let identities = keys_lookup::identities()?;
    let encrypted = encrypt_content(
        &content,
        format,
        &arguments.file,
        (&recipients, &options),
        &identities,
    )?;
    write_output(&arguments.file, arguments.in_place, encrypted.as_bytes())
}
