//! `sops-mini set` and `unset`: one value changes, nothing else.

use std::str;

use sops_mini::Format;

use crate::edit_value::{Change, apply};
use crate::key_path::{KeyPath, Step};
use crate::tree::{Node, json};

/// Takes the first line of the input as a key path, the second one as the new value (JSON; anything
/// else removes the key), and the rest as a clear document, in every format. When the change is
/// accepted, the new value is at the path, or nothing is, and the rest of the document is the same.
pub fn check(input: &[u8]) {
    let Ok(input) = str::from_utf8(input) else {
        return;
    };
    let mut parts = input.splitn(3, '\n');
    let (Some(path), Some(value), Some(document)) = (parts.next(), parts.next(), parts.next())
    else {
        return;
    };
    let Ok(path) = KeyPath::parse(path) else {
        return;
    };
    let change = serde_json::from_str(value).map_or(Change::Unset, Change::Set);
    for format in [Format::Yaml, Format::Json, Format::Toml] {
        let Ok(edited) = apply(document, format, &path, &change) else {
            continue;
        };
        // An empty YAML document reads as an empty map.
        let before = match Node::parse(document, format) {
            Some(Node::Null) => Node::Map(Vec::new()),
            Some(node) => node,
            None => panic!("a document that is not valid {format} was edited"),
        };
        let after = Node::parse(&edited, format)
            .unwrap_or_else(|| panic!("the edited document is not valid {format}:\n{}", *edited));
        assert_only_change(&before, &after, &path.steps, &change, &edited);
    }
}

/// Follows the path in both documents: at each level, everything outside the path is unchanged.
fn assert_only_change(before: &Node, after: &Node, steps: &[Step], change: &Change, text: &str) {
    let Some((step, rest)) = steps.split_first() else {
        let Change::Set(value) = change else {
            return;
        };
        assert!(
            after.numbers_as_floats() == json(value).numbers_as_floats(),
            "the value is not the one set:\n{text}"
        );
        return;
    };
    let removed = rest.is_empty() && *change == Change::Unset;
    match step {
        Step::Key(key) => {
            assert!(
                without(before, key) == without(after, key),
                "another entry changed next to `{key}`:\n{text}"
            );
            match after.get(key) {
                None => assert!(removed, "`{key}` is missing:\n{text}"),
                Some(_) if removed => panic!("`{key}` is still there:\n{text}"),
                Some(child) => {
                    let previous = before.get(key).unwrap_or(&Node::Null);
                    assert_only_change(previous, child, rest, change, text);
                }
            }
        }
        Step::Index(index) => {
            let (Node::List(before), Node::List(after)) = (before, after) else {
                panic!("not a list:\n{text}");
            };
            let mut expected = before.clone();
            if removed {
                expected.remove(*index);
            } else {
                assert_only_change(&before[*index], &after[*index], rest, change, text);
                expected[*index] = after[*index].clone();
            }
            assert!(
                *after == expected,
                "another item of the list changed:\n{text}"
            );
        }
    }
}

/// The entries of a map other than `key`, sorted: TOML may write a new table elsewhere. A null or empty
/// value has none: setting a key below it makes it a map.
fn without<'n>(node: &'n Node, key: &str) -> Vec<&'n (String, Node)> {
    let Node::Map(entries) = node else {
        return Vec::new();
    };
    let mut others: Vec<_> = entries.iter().filter(|(name, _)| name != key).collect();
    others.sort_by(|a, b| a.0.cmp(&b.0));
    others
}
