//! `sops-mini recipients`: lists the recipients of a file, one per line, without any key.

use std::io::{self, Write as _};
use std::path::Path;

use super::files::read_input;
use super::{format_of, recipient_names};
use crate::args::Arguments;
use crate::error::CliError;

pub(super) fn run(arguments: &Arguments) -> Result<(), CliError> {
    let format = format_of(arguments)?;
    let file = read_input(&arguments.file)?;
    let recipients = sops_mini::recipients(&file, format)?;
    let mut output = io::stdout().lock();
    for name in recipient_names(&recipients) {
        writeln!(output, "{name}").map_err(|error| CliError::io(Path::new("<stdout>"), error))?;
    }
    Ok(())
}
