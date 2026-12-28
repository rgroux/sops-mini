//! `set` / `unset` on a TOML document, with `toml_edit`: comments and layout are kept.

use serde_json::Value as Json;
use toml_edit::{Array, DocumentMut, InlineTable, Item, Table, Value};

use super::{Change, not_a_list, not_a_map, not_found};
use crate::key_path::{KeyPath, Step};

pub(super) fn apply(clear: &str, path: &KeyPath, change: &Change) -> Result<String, String> {
    let mut document: DocumentMut = clear
        .parse()
        .map_err(|error| format!("invalid TOML: {error}"))?;
    edit(document.as_item_mut(), &path.steps, 0, change)?;
    let edited = document.to_string();
    // A value can be nested deeper than what TOML parsers accept.
    if edited.parse::<DocumentMut>().is_err() {
        return Err("this change cannot be written in TOML".to_owned());
    }
    Ok(edited)
}

fn edit(item: &mut Item, steps: &[Step], done: usize, change: &Change) -> Result<(), String> {
    let Some(step) = steps.get(done) else {
        return Ok(());
    };
    let last = done + 1 == steps.len();
    match step {
        Step::Key(key) => {
            let inline = item.is_inline_table();
            let table = item
                .as_table_like_mut()
                .ok_or_else(|| not_a_map(steps, done))?;
            if last {
                return match change {
                    Change::Set(value) => {
                        table.insert(key, Item::Value(to_toml(value)?));
                        Ok(())
                    }
                    Change::Unset => table
                        .remove(key)
                        .map(|_| ())
                        .ok_or_else(|| not_found(steps, done + 1)),
                };
            }
            if table.get(key).is_none() {
                match change {
                    Change::Unset => return Err(not_found(steps, done + 1)),
                    Change::Set(_) if matches!(steps.get(done + 1), Some(Step::Index(_))) => {
                        return Err(not_found(steps, done + 1));
                    }
                    Change::Set(_) if inline => {
                        table.insert(key, Item::Value(Value::InlineTable(InlineTable::new())));
                    }
                    Change::Set(_) => {
                        let mut new = Table::new();
                        new.set_implicit(true);
                        table.insert(key, Item::Table(new));
                    }
                }
            }
            let child = table
                .get_mut(key)
                .ok_or_else(|| not_found(steps, done + 1))?;
            edit(child, steps, done + 1, change)
        }
        Step::Index(index) => match item {
            Item::ArrayOfTables(tables) => {
                if *index >= tables.len() {
                    return Err(not_found(steps, done + 1));
                }
                if last {
                    return match change {
                        Change::Set(Json::Object(map)) => {
                            let mut table = Table::new();
                            for (key, value) in map {
                                table.insert(key, Item::Value(to_toml(value)?));
                            }
                            if let Some(slot) = tables.get_mut(*index) {
                                *slot = table;
                            }
                            Ok(())
                        }
                        Change::Set(_) => Err(format!(
                            "{}: an item of an array of tables must be a map (use --json)",
                            super::prefix(steps, done + 1)
                        )),
                        Change::Unset => {
                            tables.remove(*index);
                            Ok(())
                        }
                    };
                }
                let slot = tables
                    .get_mut(*index)
                    .ok_or_else(|| not_found(steps, done + 1))?;
                let mut child = Item::Table(std::mem::take(slot));
                let result = edit(&mut child, steps, done + 1, change);
                if let Item::Table(table) = child {
                    *slot = table;
                }
                result
            }
            Item::Value(Value::Array(array)) => edit_array(array, *index, steps, done, change),
            _ => Err(not_a_list(steps, done)),
        },
    }
}

fn edit_array(
    array: &mut Array,
    index: usize,
    steps: &[Step],
    done: usize,
    change: &Change,
) -> Result<(), String> {
    if index >= array.len() {
        return Err(not_found(steps, done + 1));
    }
    if done + 1 == steps.len() {
        match change {
            Change::Set(value) => {
                array.replace(index, to_toml(value)?);
            }
            Change::Unset => {
                array.remove(index);
            }
        }
        return Ok(());
    }
    let slot = array
        .get_mut(index)
        .ok_or_else(|| not_found(steps, done + 1))?;
    let mut child = Item::Value(std::mem::replace(slot, Value::from(false)));
    let result = edit(&mut child, steps, done + 1, change);
    if let Item::Value(value) = child {
        *slot = value;
    }
    result
}

/// A JSON value as a TOML value; maps become inline tables. TOML has no null.
fn to_toml(value: &Json) -> Result<Value, String> {
    Ok(match value {
        Json::Null => return Err("TOML has no null value".to_owned()),
        Json::Bool(flag) => Value::from(*flag),
        Json::Number(number) => match number.as_i64() {
            Some(integer) => Value::from(integer),
            None => Value::from(number.as_f64().ok_or("number out of range for TOML")?),
        },
        Json::String(text) => Value::from(text.as_str()),
        Json::Array(items) => {
            let mut array = Array::new();
            for item in items {
                array.push(to_toml(item)?);
            }
            Value::Array(array)
        }
        Json::Object(map) => {
            let mut table = InlineTable::new();
            for (key, item) in map {
                table.insert(key, to_toml(item)?);
            }
            Value::InlineTable(table)
        }
    })
}

#[cfg(test)]
#[path = "toml_tests.rs"]
mod tests;
