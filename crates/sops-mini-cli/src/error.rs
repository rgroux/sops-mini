//! Errors of the command-line tool. Messages name files and keys, never secret values.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

/// An error that stops a command.
#[derive(Debug)]
pub(crate) enum CliError {
    /// Error of the library.
    Sops(sops_mini::Error),
    /// A file could not be read or written.
    Io { path: PathBuf, source: io::Error },
    /// Any other problem, described for the user.
    Message(String),
}

impl CliError {
    pub(crate) fn io(path: &Path, source: io::Error) -> Self {
        Self::Io {
            path: path.to_owned(),
            source,
        }
    }

    pub(crate) fn message(text: impl Into<String>) -> Self {
        Self::Message(text.into())
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sops(error) => error.fmt(f),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Message(text) => f.write_str(text),
        }
    }
}

impl From<sops_mini::Error> for CliError {
    fn from(error: sops_mini::Error) -> Self {
        Self::Sops(error)
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod tests;
