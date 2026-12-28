//! Walking the values of a TOML document, and converting them to and from clear values.
//!
//! Paths follow the YAML rules: keys from the root, array items add no segment. Values are visited in
//! the order of `toml_edit` (each table's entries in order, sub-tables in place), the same for encryption
//! and decryption. The `sops` table is taken out before.

use toml_edit::{Item, Table, Value};

use crate::Error;
use crate::format::value_type::ClearValue;
use crate::tree::structured::Visit;
use crate::tree::value::corrupted;

/// Visits every scalar value of a table and its sub-tables.
pub(super) fn walk_table(
    table: &mut Table,
    path: &mut Vec<String>,
    visit: &mut Visit<'_, Value>,
) -> Result<(), Error> {
    for (key, item) in table.iter_mut() {
        path.push(key.get().to_owned());
        walk_item(item, path, visit)?;
        path.pop();
    }
    Ok(())
}

fn walk_item(
    item: &mut Item,
    path: &mut Vec<String>,
    visit: &mut Visit<'_, Value>,
) -> Result<(), Error> {
    match item {
        Item::None => Ok(()),
        Item::Value(value) => walk_value(value, path, visit),
        Item::Table(table) => walk_table(table, path, visit),
        Item::ArrayOfTables(tables) => {
            for table in tables.iter_mut() {
                walk_table(table, path, visit)?;
            }
            Ok(())
        }
    }
}

fn walk_value(
    value: &mut Value,
    path: &mut Vec<String>,
    visit: &mut Visit<'_, Value>,
) -> Result<(), Error> {
    match value {
        Value::Array(items) => {
            for item in items.iter_mut() {
                walk_value(item, path, visit)?;
            }
            Ok(())
        }
        Value::InlineTable(table) => {
            for (key, item) in table.iter_mut() {
                path.push(key.get().to_owned());
                walk_value(item, path, visit)?;
                path.pop();
            }
            Ok(())
        }
        _ => visit(path, value),
    }
}

/// Clear value of a TOML scalar (`None` for arrays and tables).
pub(super) fn to_clear(value: &Value) -> Option<ClearValue> {
    match value {
        Value::String(text) => Some(ClearValue::Str(text.value().clone())),
        Value::Integer(number) => Some(ClearValue::Int(i128::from(*number.value()))),
        Value::Float(number) => Some(ClearValue::Float(*number.value())),
        Value::Boolean(flag) => Some(ClearValue::Bool(*flag.value())),
        Value::Datetime(datetime) => Some(ClearValue::Datetime(datetime.value().to_string())),
        Value::Array(_) | Value::InlineTable(_) => None,
    }
}

/// TOML scalar for a clear value.
pub(super) fn from_clear(clear: &ClearValue, path: &[String]) -> Result<Value, Error> {
    Ok(match clear {
        ClearValue::Str(text) => Value::from(text.as_str()),
        ClearValue::Int(number) => i64::try_from(*number)
            .map(Value::from)
            .map_err(|_| corrupted(path, "integer out of the TOML range"))?,
        ClearValue::Float(number) => Value::from(*number),
        ClearValue::Bool(flag) => Value::from(*flag),
        ClearValue::Time(_) => return Err(corrupted(path, "time type in a TOML file")),
        ClearValue::Datetime(text) => text
            .parse::<toml_edit::Datetime>()
            .map(Value::from)
            .map_err(|_| corrupted(path, "invalid TOML datetime"))?,
    })
}
