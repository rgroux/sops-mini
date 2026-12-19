//! Paths of `set` and `unset`: `a.b[0].c`, or the syntax of sops, `["a"]["b"][0]["c"]`.

use std::fmt;

/// One step of a path: a key of a map, or an index in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Step {
    Key(String),
    Index(usize),
}

/// A path from the root of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct KeyPath {
    pub(crate) steps: Vec<Step>,
}

impl KeyPath {
    /// Parses `a.b[0].c` or `["a"]["b"][0]["c"]`. The first step must be a key.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let invalid = |reason: &str| format!("invalid key path `{text}`: {reason}");
        let steps = if text.starts_with('[') {
            sops_syntax(text).map_err(|reason| invalid(&reason))?
        } else {
            dotted(text).map_err(|reason| invalid(&reason))?
        };
        match steps.first() {
            None => Err(invalid("empty")),
            Some(Step::Index(_)) => Err(invalid("the root of a document is a map")),
            Some(Step::Key(_)) => Ok(Self { steps }),
        }
    }
}

impl fmt::Display for KeyPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (position, step) in self.steps.iter().enumerate() {
            match step {
                Step::Key(key) if position == 0 => f.write_str(key)?,
                Step::Key(key) => write!(f, ".{key}")?,
                Step::Index(index) => write!(f, "[{index}]")?,
            }
        }
        Ok(())
    }
}

/// `a.b[0].c`: keys separated by dots, each followed by any number of `[index]`.
fn dotted(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for segment in text.split('.') {
        let (key, mut indexes) = segment
            .find('[')
            .map_or((segment, ""), |start| segment.split_at(start));
        if key.is_empty() {
            return Err("empty key (use [\"…\"] for keys with dots or brackets)".to_owned());
        }
        steps.push(Step::Key(key.to_owned()));
        while !indexes.is_empty() {
            let (index, rest) = indexes
                .strip_prefix('[')
                .and_then(|rest| rest.split_once(']'))
                .ok_or("expected `[index]`")?;
            steps.push(Step::Index(index_of(index)?));
            indexes = rest;
        }
    }
    Ok(steps)
}

/// `["a"][0]`: quoted keys (with `\"` and `\\`) and indexes, in brackets.
fn sops_syntax(text: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    let mut rest = text;
    while !rest.is_empty() {
        rest = rest.strip_prefix('[').ok_or("expected `[`")?;
        if let Some(quoted) = rest.strip_prefix('"') {
            let mut key = String::new();
            let mut characters = quoted.char_indices();
            let end = loop {
                match characters.next() {
                    Some((position, '"')) => break position,
                    Some((_, '\\')) => match characters.next() {
                        Some((_, escaped @ ('"' | '\\'))) => key.push(escaped),
                        _ => return Err("invalid escape in a key".to_owned()),
                    },
                    Some((_, character)) => key.push(character),
                    None => return Err("unterminated key".to_owned()),
                }
            };
            rest = quoted[end + 1..].strip_prefix(']').ok_or("expected `]`")?;
            steps.push(Step::Key(key));
        } else {
            let (index, after) = rest.split_once(']').ok_or("expected `]`")?;
            steps.push(Step::Index(index_of(index)?));
            rest = after;
        }
    }
    Ok(steps)
}

fn index_of(text: &str) -> Result<usize, String> {
    if text.is_empty() || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!("`{text}` is not a list index"));
    }
    text.parse()
        .map_err(|_| format!("`{text}` is not a list index"))
}

#[cfg(test)]
#[path = "key_path_tests.rs"]
mod tests;
