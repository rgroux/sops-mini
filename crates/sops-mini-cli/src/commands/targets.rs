//! The files of `updatekeys` when it is given several paths, a directory or a pattern.
//!
//! A directory is searched recursively for sops files: other files are skipped, as are `.git` and
//! `target` directories and symbolic links. A pattern (`secrets/**/*.yaml`, quoted so that the shell
//! does not expand it) is matched the same way, but every file it matches must be a sops file. A file
//! given by name is always kept: it is checked like a single file.

use std::fs;
use std::path::{Path, PathBuf};

use regex::Regex;
use sops_mini::detect_format;

use crate::error::CliError;

/// Directories never searched.
const SKIPPED_DIRECTORIES: [&str; 2] = [".git", "target"];

/// True for a path that holds `*` or `?` and does not exist: a pattern to expand.
pub(super) fn is_pattern(path: &Path) -> bool {
    let text = path.to_string_lossy();
    text.contains(['*', '?']) && fs::symlink_metadata(path).is_err()
}

/// True for an existing directory (not a symbolic link to one).
pub(super) fn is_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// Every file to update, sorted, without duplicates.
pub(super) fn resolve(paths: &[PathBuf]) -> Result<Vec<PathBuf>, CliError> {
    let mut files = Vec::new();
    for path in paths {
        if is_directory(path) {
            let mut found = Vec::new();
            walk(path, &mut found)?;
            files.extend(found.into_iter().filter(|file| is_sops_file(file)));
        } else if is_pattern(path) {
            let matched = expand(path)?;
            if matched.is_empty() {
                return Err(CliError::message(format!(
                    "{}: no file matches this pattern",
                    path.display()
                )));
            }
            files.extend(matched);
        } else {
            files.push(path.clone());
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err(CliError::message("no sops file found"));
    }
    Ok(files)
}

/// The files under `directory`, recursively, without symbolic links nor skipped directories.
fn walk(directory: &Path, found: &mut Vec<PathBuf>) -> Result<(), CliError> {
    let error = |source| CliError::io(directory, source);
    let mut entries = fs::read_dir(directory)
        .map_err(error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(error)?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let path = entry.path();
        let kind = entry
            .file_type()
            .map_err(|source| CliError::io(&path, source))?;
        if kind.is_dir() {
            if !SKIPPED_DIRECTORIES.contains(&entry.file_name().to_string_lossy().as_ref()) {
                walk(&path, found)?;
            }
        } else if kind.is_file() {
            found.push(path);
        }
    }
    Ok(())
}

/// A sops file: its format is supported and it has valid `sops` metadata.
fn is_sops_file(path: &Path) -> bool {
    let Ok(format) = detect_format(path) else {
        return false;
    };
    fs::read_to_string(path).is_ok_and(|text| sops_mini::recipients(&text, format).is_ok())
}

/// The files matching a pattern, searched from its directory part without wildcards.
fn expand(pattern: &Path) -> Result<Vec<PathBuf>, CliError> {
    let text = pattern.to_string_lossy().replace('\\', "/");
    let fixed: Vec<&str> = text
        .split('/')
        .take_while(|part| !part.contains(['*', '?']))
        .collect();
    let base = fixed.join("/");
    let root = if base.is_empty() {
        Path::new(".")
    } else {
        Path::new(&base)
    };
    let mut found = Vec::new();
    if is_directory(root) {
        walk(root, &mut found)?;
    }
    let matcher = glob_regex(&text)?;
    Ok(found
        .into_iter()
        .filter(|path| {
            let relative = path.strip_prefix("./").unwrap_or(path);
            matcher.is_match(&relative.to_string_lossy().replace('\\', "/"))
        })
        .collect())
}

/// Regular expression of a pattern: `**` matches any number of directories, `*` any characters but
/// `/`, `?` one character but `/`.
pub(super) fn glob_regex(pattern: &str) -> Result<Regex, CliError> {
    let original = pattern;
    let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
    let mut expression = String::from("^");
    let mut rest = pattern;
    while let Some(character) = rest.chars().next() {
        if let Some(after) = rest.strip_prefix("**/") {
            expression.push_str("(?:.*/)?");
            rest = after;
        } else if let Some(after) = rest.strip_prefix("**") {
            expression.push_str(".*");
            rest = after;
        } else {
            match character {
                '*' => expression.push_str("[^/]*"),
                '?' => expression.push_str("[^/]"),
                other => expression.push_str(&regex::escape(&other.to_string())),
            }
            rest = &rest[character.len_utf8()..];
        }
    }
    expression.push('$');
    Regex::new(&expression)
        .map_err(|error| CliError::message(format!("{original}: invalid pattern ({error})")))
}

#[cfg(test)]
#[path = "targets_tests.rs"]
mod tests;
