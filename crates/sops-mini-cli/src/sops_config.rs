//! `.sops.yaml` creation rules: the recipients of a new file, chosen by its path.
//!
//! Supported: `path_regex`, `age`, `hc_vault_transit_uri`, and one encryption rule:
//! `unencrypted_suffix: _unencrypted`, `encrypted_regex` or `unencrypted_regex`. Other key services and
//! encryption rules are refused, so that a file is never encrypted differently from what the
//! configuration asks. Other top-level sections (`stores`, `destination_rules`) are ignored.

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use yaml_serde::{Mapping, Value};

use crate::error::CliError;

/// Names of the configuration file, in the order sops looks for them.
const FILE_NAMES: [&str; 2] = [".sops.yaml", ".sops.yml"];

/// One creation rule.
#[derive(Debug)]
pub(crate) struct CreationRule {
    path_regex: Option<Regex>,
    pub(crate) age: Vec<String>,
    pub(crate) vault: Vec<String>,
    /// `encrypted_regex` of the rule, for new files.
    pub(crate) encrypted_regex: Option<String>,
    /// `unencrypted_regex` of the rule, for new files.
    pub(crate) unencrypted_regex: Option<String>,
}

/// A loaded `.sops.yaml`.
#[derive(Debug)]
pub(crate) struct SopsConfig {
    path: PathBuf,
    directory: PathBuf,
    rules: Vec<CreationRule>,
}

/// Finds `.sops.yaml` in `start` or one of its parents.
pub(crate) fn find(start: &Path) -> Option<PathBuf> {
    start.ancestors().find_map(|directory| {
        FILE_NAMES
            .iter()
            .map(|name| directory.join(name))
            .find(|candidate| candidate.is_file())
    })
}

impl SopsConfig {
    /// Loads and checks a configuration file.
    pub(crate) fn load(path: &Path) -> Result<Self, CliError> {
        let text = fs::read_to_string(path).map_err(|error| CliError::io(path, error))?;
        Self::parse(&text, path)
    }

    fn parse(text: &str, path: &Path) -> Result<Self, CliError> {
        let invalid = |reason: &str| CliError::message(format!("{}: {reason}", path.display()));
        let document: Value = yaml_serde::from_str(text).map_err(|_| invalid("not valid YAML"))?;
        let rules = match document.get("creation_rules") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Sequence(rules)) => rules
                .iter()
                .map(|rule| {
                    rule.as_mapping()
                        .ok_or_else(|| invalid("a creation rule is not a map"))
                        .and_then(|rule| parse_rule(rule).map_err(|reason| invalid(&reason)))
                })
                .collect::<Result<_, _>>()?,
            Some(_) => return Err(invalid("`creation_rules` is not a list")),
        };
        let directory = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
        Ok(Self {
            path: path.to_owned(),
            directory,
            rules,
        })
    }

    /// The first rule that applies to `file`.
    ///
    /// `path_regex` is tried on the path relative to the directory of `.sops.yaml` and on the path as
    /// given, with `/` separators.
    pub(crate) fn rule_for(&self, file: &Path) -> Result<&CreationRule, CliError> {
        let absolute = if file.is_absolute() {
            file.to_owned()
        } else {
            std::env::current_dir()
                .map_err(|error| CliError::io(file, error))?
                .join(file)
        };
        let directory =
            std::path::absolute(&self.directory).unwrap_or_else(|_| self.directory.clone());
        let candidates = [
            absolute.strip_prefix(&directory).ok().map(slashes),
            Some(slashes(file)),
        ];
        self.rules
            .iter()
            .find(|rule| match &rule.path_regex {
                None => true,
                Some(regex) => candidates.iter().flatten().any(|path| regex.is_match(path)),
            })
            .ok_or_else(|| {
                CliError::message(format!(
                    "no creation rule of {} matches {}",
                    self.path.display(),
                    file.display()
                ))
            })
    }
}

fn parse_rule(rule: &Mapping) -> Result<CreationRule, String> {
    let mut parsed = CreationRule {
        path_regex: None,
        age: Vec::new(),
        vault: Vec::new(),
        encrypted_regex: None,
        unencrypted_regex: None,
    };
    let mut explicit_suffix = false;
    for (key, value) in rule {
        let name = key.as_str().unwrap_or_default();
        match name {
            "path_regex" => {
                let pattern = value.as_str().ok_or("`path_regex` is not text")?;
                parsed.path_regex = Some(
                    Regex::new(pattern).map_err(|_| format!("invalid path_regex `{pattern}`"))?,
                );
            }
            "age" => parsed.age = list(value, name)?,
            "hc_vault_transit_uri" => parsed.vault = list(value, name)?,
            "unencrypted_suffix" if value.as_str() == Some("_unencrypted") => {
                explicit_suffix = true;
            }
            "encrypted_regex" => parsed.encrypted_regex = Some(rule_regex(value, name)?),
            "unencrypted_regex" => parsed.unencrypted_regex = Some(rule_regex(value, name)?),
            "pgp" | "kms" | "gcp_kms" | "azure_keyvault" | "hckms" if is_empty(value) => {}
            "pgp" | "kms" | "gcp_kms" | "azure_keyvault" | "hckms" | "key_groups"
            | "shamir_threshold" => {
                return Err(format!(
                    "`{name}` in a creation rule is not supported by sops-mini"
                ));
            }
            other => {
                return Err(format!(
                    "creation rule field `{other}` is not supported by sops-mini"
                ));
            }
        }
    }
    let rules = usize::from(explicit_suffix)
        + usize::from(parsed.encrypted_regex.is_some())
        + usize::from(parsed.unencrypted_regex.is_some());
    if rules > 1 {
        // sops refuses it too.
        return Err(
            "a creation rule has more than one of unencrypted_suffix, encrypted_regex and \
             unencrypted_regex"
                .to_owned(),
        );
    }
    if parsed.age.is_empty() && parsed.vault.is_empty() {
        return Err("a creation rule has neither `age` nor `hc_vault_transit_uri`".to_owned());
    }
    Ok(parsed)
}

/// A rule pattern: text and a valid regular expression (checked here, so that the error names
/// `.sops.yaml`).
fn rule_regex(value: &Value, name: &str) -> Result<String, String> {
    let pattern = value
        .as_str()
        .ok_or_else(|| format!("`{name}` is not text"))?;
    Regex::new(pattern).map_err(|_| format!("invalid {name} `{pattern}`"))?;
    Ok(pattern.to_owned())
}

/// A comma-separated text or a list of texts.
fn list(value: &Value, name: &str) -> Result<Vec<String>, String> {
    let items: Vec<String> = match value {
        Value::String(text) => text.split(',').map(str::to_owned).collect(),
        Value::Sequence(items) => items
            .iter()
            .map(|item| item.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .ok_or_else(|| format!("`{name}` holds something else than text"))?,
        _ => return Err(format!("`{name}` is not text or a list")),
    };
    Ok(items
        .iter()
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
        .collect())
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Sequence(items) => items.is_empty(),
        _ => false,
    }
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
#[path = "sops_config_tests.rs"]
mod tests;
