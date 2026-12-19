//! Walking the values of a JSON document, and converting them to and from clear values.
//!
//! Paths follow the YAML rules: object keys from the root, array items add no segment. Values are
//! visited in document order (objects keep their key order), the same for encryption and decryption.

use serde_json::{Map, Number, Value};

use crate::Error;
use crate::format::value_type::ClearValue;
use crate::tree::structured::Visit;
use crate::tree::value::corrupted;

/// Visits every scalar of an object (`null` excepted), in document order.
pub(super) fn walk_object(
    map: &mut Map<String, Value>,
    path: &mut Vec<String>,
    visit: &mut Visit<'_, Value>,
) -> Result<(), Error> {
    for (key, item) in map.iter_mut() {
        path.push(key.clone());
        walk_value(item, path, visit)?;
        path.pop();
    }
    Ok(())
}

fn walk_value(
    value: &mut Value,
    path: &mut Vec<String>,
    visit: &mut Visit<'_, Value>,
) -> Result<(), Error> {
    match value {
        // sops leaves `null` as it is, outside the MAC.
        Value::Null => Ok(()),
        Value::Array(items) => {
            for item in items {
                walk_value(item, path, visit)?;
            }
            Ok(())
        }
        Value::Object(map) => walk_object(map, path, visit),
        Value::Bool(_) | Value::Number(_) | Value::String(_) => visit(path, value),
    }
}

/// Clear value of a JSON scalar (`None` for `null`, arrays and objects).
///
/// Like sops (Go `json.Number`), a number is an integer when it is written without fraction or
/// exponent and fits in 64 bits; any other number is a float.
pub(super) fn to_clear(value: &Value) -> Option<ClearValue> {
    match value {
        Value::String(text) => Some(ClearValue::Str(text.clone())),
        Value::Bool(flag) => Some(ClearValue::Bool(*flag)),
        Value::Number(number) => Some(match number.as_i64() {
            Some(integer) => ClearValue::Int(i128::from(integer)),
            None => ClearValue::Float(number.as_f64()?),
        }),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
    }
}

/// JSON scalar for a clear value.
pub(super) fn from_clear(clear: &ClearValue, path: &[String]) -> Result<Value, Error> {
    Ok(match clear {
        ClearValue::Str(text) => Value::String(text.clone()),
        ClearValue::Bool(flag) => Value::Bool(*flag),
        ClearValue::Int(integer) => i64::try_from(*integer)
            .map(Value::from)
            .map_err(|_| corrupted(path, "integer out of the 64-bit range"))?,
        ClearValue::Float(float) => Number::from_f64(*float)
            .map(Value::Number)
            .ok_or_else(|| corrupted(path, "number not representable in JSON"))?,
        ClearValue::Datetime(_) => return Err(corrupted(path, "datetime type in a JSON file")),
    })
}
