//! Document formats and their detection from a file name.

use std::fmt;
use std::path::Path;
use std::str::FromStr;

use crate::Error;

/// Format of a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// YAML, fully compatible with `sops`.
    Yaml,
    /// TOML: a `sops-mini` extension, **not readable by `sops`** (feature `toml`).
    Toml,
    /// JSON, compatible with `sops` (feature `json`, on by default).
    Json,
    /// Any other file, encrypted as one value in the JSON envelope of `sops` (feature `json`).
    Binary,
}

impl Format {
    /// Lower-case name, as used by `--input-type` / `--output-type`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Yaml => "yaml",
            Self::Toml => "toml",
            Self::Json => "json",
            Self::Binary => "binary",
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Yaml => "YAML",
            Self::Toml => "TOML",
            Self::Json => "JSON",
            Self::Binary => "binary",
        })
    }
}

impl FromStr for Format {
    type Err = Error;

    /// Parses a format name (`yaml`, `yml`, `toml`, `json`, `binary`), case-insensitive.
    fn from_str(name: &str) -> Result<Self, Error> {
        match name.to_ascii_lowercase().as_str() {
            "yaml" | "yml" => Ok(Self::Yaml),
            "toml" => Ok(Self::Toml),
            "json" => Ok(Self::Json),
            "binary" => Ok(Self::Binary),
            other => Err(unsupported_format(other)),
        }
    }
}

/// Detects the format of a file from its extension, like `sops` does.
///
/// `.yaml` / `.yml` give [`Format::Yaml`], `.json` gives [`Format::Json`], `.toml` gives
/// [`Format::Toml`] (a sops-mini extension: sops treats it as binary). dotenv (`.env`) and INI (`.ini`),
/// handled by `sops` but not by `sops-mini`, give [`Error::Unsupported`]. Any other name, with or
/// without extension, gives [`Format::Binary`], as in `sops`.
///
/// # Errors
/// [`Error::Unsupported`] for dotenv and INI files.
pub fn detect_format(path: &Path) -> Result<Format, Error> {
    // sops tests the end of the file name (so `.env` alone is a dotenv file), not `Path::extension`.
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match name.rsplit_once('.').map(|(_, extension)| extension) {
        Some(extension @ ("yaml" | "yml" | "toml" | "json" | "env" | "ini")) => extension.parse(),
        _ => Ok(Format::Binary),
    }
}

/// Error for a format that `sops-mini` does not handle, naming it as precisely as possible.
fn unsupported_format(name: &str) -> Error {
    let what = match name {
        "env" | "dotenv" => "dotenv format".to_owned(),
        "ini" => "INI format".to_owned(),
        other => format!("format `{other}`"),
    };
    Error::Unsupported { what }
}

#[cfg(test)]
#[path = "detect_tests.rs"]
mod tests;
