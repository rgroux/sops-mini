//! `sops-mini decrypt`: decrypts a file with the identities of the user.

use super::files::{read_input, write_output};
use super::{decrypt_content, format_of};
use crate::args::Arguments;
use crate::error::CliError;
use crate::keys_lookup;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let format = format_of(arguments)?;
    let encrypted = read_input(&arguments.file)?;
    let identities = keys_lookup::identities()?;
    let clear = decrypt_content(&encrypted, format, &identities)?;
    write_output(&arguments.file, arguments.in_place, &clear)
}
