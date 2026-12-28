//! One tree for the documents of every format, read by the parsers of the ecosystem (not by
//! sops-mini), to compare documents.

use sops_mini::Format;
use toml_edit::{DocumentMut, Item, TableLike, Value as Toml};
use yaml_serde::Value as Yaml;

use crate::format::json_node;
use crate::format::resolve;
use crate::format::value_type::ClearValue;

/// A parsed document, or a part of it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    Null,
    Scalar(Scalar),
    List(Vec<Node>),
    /// Entries, in document order.
    Map(Vec<(String, Node)>),
}

/// A scalar: its type, and its text as sops hashes it in the MAC (`True`, `1.5`, `-3`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Scalar {
    pub(crate) kind: Kind,
    pub(crate) text: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Text,
    Integer,
    Float,
    Boolean,
    Datetime,
}

impl Node {
    /// Parses a YAML, JSON or TOML document; `None` when it is not valid.
    pub(crate) fn parse(text: &str, format: Format) -> Option<Self> {
        match format {
            Format::Yaml => {
                // The parser takes a byte order mark for a column.
                let text = text.strip_prefix('\u{feff}').unwrap_or(text);
                yaml_serde::from_str(text).ok().map(|value| yaml(&value))
            }
            Format::Json => serde_json::from_str(text).ok().map(|node| json_node(&node)),
            Format::Toml => text
                .parse::<DocumentMut>()
                .ok()
                .map(|document| table(document.as_table())),
            _ => None,
        }
    }

    /// The same YAML document with the numbers and dates of sops (`0644`, `2020-01-01`), strings for the parser. A quoted string
    /// changes too: the parser does not tell the difference.
    pub(crate) fn scalars_of_sops(&self) -> Self {
        match self {
            Self::Null => Self::Null,
            Self::Scalar(found) => match (found.kind, resolve::read(&found.text)) {
                (Kind::Text, Some(ClearValue::Int(integer))) => {
                    scalar(Kind::Integer, integer.to_string())
                }
                (Kind::Text, Some(ClearValue::Float(number))) => float(number),
                (Kind::Text, Some(ClearValue::Time(ref text))) => {
                    scalar(Kind::Datetime, text.as_str())
                }
                _ => Self::Scalar(found.clone()),
            },
            Self::List(items) => Self::List(items.iter().map(Self::scalars_of_sops).collect()),
            Self::Map(entries) => Self::Map(
                entries
                    .iter()
                    .map(|(key, node)| (key.clone(), node.scalars_of_sops()))
                    .collect(),
            ),
        }
    }

    /// The same document with every number as a float: a JSON value set in a YAML or TOML document.
    pub(crate) fn numbers_as_floats(&self) -> Self {
        match self {
            Self::Null => Self::Null,
            Self::Scalar(Scalar {
                kind: Kind::Integer | Kind::Float,
                text,
            }) => float(text.parse().unwrap_or(f64::NAN)),
            Self::Scalar(other) => Self::Scalar(other.clone()),
            Self::List(items) => Self::List(items.iter().map(Self::numbers_as_floats).collect()),
            Self::Map(entries) => Self::Map(
                entries
                    .iter()
                    .map(|(key, node)| (key.clone(), node.numbers_as_floats()))
                    .collect(),
            ),
        }
    }

    pub(crate) fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Map(entries) => entries
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, node)| node),
            _ => None,
        }
    }

    /// Calls `visit` for every scalar in document order, with the keys that lead to it.
    pub(crate) fn walk<'n>(
        &'n self,
        path: &mut Vec<&'n str>,
        visit: &mut dyn FnMut(&[&str], &Scalar),
    ) {
        match self {
            Self::Null => {}
            Self::Scalar(scalar) => visit(path, scalar),
            Self::List(items) => {
                for item in items {
                    item.walk(path, visit);
                }
            }
            Self::Map(entries) => {
                for (key, node) in entries {
                    path.push(key);
                    node.walk(path, visit);
                    path.pop();
                }
            }
        }
    }
}

fn scalar(kind: Kind, text: impl Into<String>) -> Node {
    Node::Scalar(Scalar {
        kind,
        text: text.into(),
    })
}

fn boolean(flag: bool) -> Node {
    scalar(Kind::Boolean, if flag { "True" } else { "False" })
}

fn float(number: f64) -> Node {
    scalar(Kind::Float, number.to_string())
}

fn yaml(value: &Yaml) -> Node {
    match value {
        Yaml::Null => Node::Null,
        Yaml::Bool(flag) => boolean(*flag),
        Yaml::Number(number) => match (number.as_i64(), number.as_u64()) {
            (Some(integer), _) => scalar(Kind::Integer, integer.to_string()),
            (None, Some(integer)) => scalar(Kind::Integer, integer.to_string()),
            (None, None) => float(number.as_f64().unwrap_or(f64::NAN)),
        },
        Yaml::String(text) => scalar(Kind::Text, text),
        Yaml::Sequence(items) => Node::List(items.iter().map(yaml).collect()),
        Yaml::Mapping(entries) => Node::Map(
            entries
                .iter()
                .map(|(key, value)| (yaml_key(key), yaml(value)))
                .collect(),
        ),
        Yaml::Tagged(tagged) => yaml(&tagged.value),
    }
}

/// The text of a key; one that is not a string (`1:`, `true:`) only has to differ from the others.
fn yaml_key(key: &Yaml) -> String {
    match key {
        Yaml::String(text) => text.clone(),
        other => format!("{other:?}"),
    }
}

/// A JSON document, with the keys written twice.
fn json_node(node: &json_node::Node) -> Node {
    match node {
        json_node::Node::Scalar(value) => json(value),
        json_node::Node::Array(items) => Node::List(items.iter().map(json_node).collect()),
        json_node::Node::Object(entries) => Node::Map(
            entries
                .iter()
                .map(|(key, node)| (key.clone(), json_node(node)))
                .collect(),
        ),
    }
}

/// JSON has one type of number (sops writes `1.0` back as `1`): the text is enough to compare them.
pub(crate) fn json(value: &serde_json::Value) -> Node {
    match value {
        serde_json::Value::Null => Node::Null,
        serde_json::Value::Bool(flag) => boolean(*flag),
        serde_json::Value::Number(number) => match number.as_i64() {
            Some(integer) => scalar(Kind::Float, integer.to_string()),
            None => float(number.as_f64().unwrap_or(f64::NAN)),
        },
        serde_json::Value::String(text) => scalar(Kind::Text, text),
        serde_json::Value::Array(items) => Node::List(items.iter().map(json).collect()),
        serde_json::Value::Object(entries) => Node::Map(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), json(value)))
                .collect(),
        ),
    }
}

fn table(table: &dyn TableLike) -> Node {
    Node::Map(
        table
            .iter()
            .map(|(key, item)| (key.to_owned(), toml_item(item)))
            .collect(),
    )
}

fn toml_item(item: &Item) -> Node {
    match item {
        Item::None => Node::Null,
        Item::Value(value) => toml_value(value),
        Item::Table(inner) => table(inner),
        Item::ArrayOfTables(tables) => {
            Node::List(tables.iter().map(|inner| table(inner)).collect())
        }
    }
}

fn toml_value(value: &Toml) -> Node {
    match value {
        Toml::String(text) => scalar(Kind::Text, text.value()),
        Toml::Integer(number) => scalar(Kind::Integer, number.value().to_string()),
        Toml::Float(number) => float(*number.value()),
        Toml::Boolean(flag) => boolean(*flag.value()),
        Toml::Datetime(date) => scalar(Kind::Datetime, date.value().to_string()),
        Toml::Array(items) => Node::List(items.iter().map(toml_value).collect()),
        Toml::InlineTable(inner) => table(inner),
    }
}
