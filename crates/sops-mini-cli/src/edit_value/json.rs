//! `set` / `unset` on a JSON document (sops-mini writes JSON in its own layout anyway).

use std::collections::HashSet;
use std::fmt;

use serde::de::{Deserialize, Deserializer, Error as _, MapAccess, SeqAccess, Visitor};
use serde_json::Value;

use super::{Change, not_a_list, not_a_map, not_found};
use crate::key_path::{KeyPath, Step};

pub(super) fn apply(clear: &str, path: &KeyPath, change: &Change) -> Result<String, String> {
    // The library keeps both, `Value` would keep the last one only.
    serde_json::from_str::<UniqueKeys>(clear).map_err(|error| format!("invalid JSON: {error}"))?;
    let mut root: Value =
        serde_json::from_str(clear).map_err(|error| format!("invalid JSON: {error}"))?;
    edit(&mut root, &path.steps, 0, change)?;
    let mut text =
        serde_json::to_string_pretty(&root).map_err(|error| format!("invalid JSON: {error}"))?;
    text.push('\n');
    // A value can be nested deeper than what the JSON parser accepts.
    if serde_json::from_str::<Value>(&text).is_err() {
        return Err("this change cannot be written in JSON".to_owned());
    }
    Ok(text)
}

/// Any JSON document without a key written twice in the same object.
struct UniqueKeys;

impl<'de> Deserialize<'de> for UniqueKeys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Self)
    }
}

impl<'de> Visitor<'de> for UniqueKeys {
    type Value = Self;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> Result<Self, E> {
        Ok(self)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Self, A::Error> {
        while items.next_element::<Self>()?.is_some() {}
        Ok(self)
    }

    fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Self, A::Error> {
        let mut keys = HashSet::new();
        while let Some((key, Self)) = entries.next_entry::<String, Self>()? {
            if let Some(key) = keys.replace(key) {
                return Err(A::Error::custom(format!("key `{key}` written twice")));
            }
        }
        Ok(self)
    }
}

/// Applies the change below `node`, `done` steps of the path being already walked.
pub(super) fn edit(
    node: &mut Value,
    steps: &[Step],
    done: usize,
    change: &Change,
) -> Result<(), String> {
    let Some(step) = steps.get(done) else {
        return Ok(());
    };
    let last = done + 1 == steps.len();
    match (node, step) {
        (Value::Object(map), Step::Key(key)) => {
            if last {
                return match change {
                    Change::Set(value) => {
                        map.insert(key.clone(), value.clone());
                        Ok(())
                    }
                    Change::Unset => map
                        .shift_remove(key)
                        .map(|_| ())
                        .ok_or_else(|| not_found(steps, done + 1)),
                };
            }
            match (map.get_mut(key), change) {
                (Some(child), _) if !child.is_null() => edit(child, steps, done + 1, change),
                (_, Change::Unset) => Err(not_found(steps, done + 1)),
                (_, Change::Set(value)) => {
                    let value = super::nested(steps, done + 1, value)?;
                    map.insert(key.clone(), value);
                    Ok(())
                }
            }
        }
        (Value::Array(items), Step::Index(index)) => {
            if *index >= items.len() {
                return Err(not_found(steps, done + 1));
            }
            if !last {
                return edit(&mut items[*index], steps, done + 1, change);
            }
            match change {
                Change::Set(value) => items[*index] = value.clone(),
                Change::Unset => {
                    items.remove(*index);
                }
            }
            Ok(())
        }
        (_, Step::Key(_)) => Err(not_a_map(steps, done)),
        (_, Step::Index(_)) => Err(not_a_list(steps, done)),
    }
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod tests;
