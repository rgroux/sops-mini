//!
//! The main check uses `yaml_serde` as an oracle: for every reference file, the values found by the
//! scanner (path, value, order) must be exactly the leaves that `yaml_serde` reads.

use std::fs;
use std::path::{Path, PathBuf};

use yaml_serde::Value;

use super::scan;
use crate::Error;
use crate::format::value_type::ClearValue;
use crate::test_support::reference;
use crate::tree::value::additional_data;
use crate::yaml::document::ScalarStyle;

/// Every YAML reference file, relative to `tests/sops_reference`.
fn reference_files() -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/sops_reference");
    let mut files = Vec::new();
    for folder in ["clear", "encrypted", "decrypted"] {
        for entry in fs::read_dir(root.join(folder)).unwrap() {
            let name = entry.unwrap().file_name().into_string().unwrap();
            // The folders also hold the JSON reference files.
            if Path::new(&name)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("yaml"))
            {
                files.push(format!("{folder}/{name}"));
            }
        }
    }
    files.sort();
    files
}

/// Non-null scalar leaves read by `yaml_serde`, in order; list items keep the path of their list.
fn oracle_leaves(value: &Value, path: &mut Vec<String>, leaves: &mut Vec<(String, ClearValue)>) {
    match value {
        Value::Mapping(mapping) => {
            for (key, child) in mapping {
                path.push(key_text(key));
                oracle_leaves(child, path, leaves);
                path.pop();
            }
        }
        Value::Sequence(items) => {
            for item in items {
                oracle_leaves(item, path, leaves);
            }
        }
        Value::Null => {}
        Value::Bool(flag) => leaves.push((additional_data(path), ClearValue::Bool(*flag))),
        Value::String(text) => leaves.push((additional_data(path), ClearValue::Str(text.clone()))),
        Value::Number(number) => {
            let value = number.as_i64().map_or_else(
                || ClearValue::Float(number.as_f64().unwrap()),
                |integer| ClearValue::Int(i128::from(integer)),
            );
            leaves.push((additional_data(path), value));
        }
        Value::Tagged(_) => panic!("tagged value in a reference file"),
    }
}

fn key_text(key: &Value) -> String {
    match key {
        Value::String(text) => text.clone(),
        other => yaml_serde::to_string(other).unwrap().trim_end().to_owned(),
    }
}

#[test]
fn scanner_agrees_with_yaml_serde_on_every_reference_file() {
    for file in reference_files() {
        let source = reference(&file);
        if file == "clear/10-flow-style.yaml" {
            assert!(
                matches!(scan(&source), Err(Error::Unsupported { .. })),
                "{file}"
            );
            continue;
        }
        let document = scan(&source).unwrap_or_else(|error| panic!("{file}: {error}"));
        let found: Vec<_> = document
            .scalars
            .iter()
            .filter_map(|scalar| {
                let value = if scalar.sops_only {
                    // A date: a string for `yaml_serde`.
                    ClearValue::Str(source[scalar.span.clone()].to_owned())
                } else {
                    scalar.value.clone()?
                };
                Some((additional_data(&scalar.path), value))
            })
            .collect();
        let mut expected = Vec::new();
        oracle_leaves(
            &yaml_serde::from_str(&source).unwrap(),
            &mut Vec::new(),
            &mut expected,
        );
        assert_eq!(found, expected, "{file}");
    }
}

#[test]
fn spans_cover_the_value_text() {
    let source =
        "a: plain # comment\nb: \"quoted\"\nc: 'single'\nd: |\n  line 1\n  line 2\n\ne: end\n";
    let document = scan(source).unwrap();
    let texts: Vec<_> = document
        .scalars
        .iter()
        .map(|scalar| &source[scalar.span.clone()])
        .collect();
    assert_eq!(
        texts,
        [
            "plain",
            "\"quoted\"",
            "'single'",
            "|\n  line 1\n  line 2",
            "end"
        ]
    );
    let styles: Vec<_> = document.scalars.iter().map(|scalar| scalar.style).collect();
    assert_eq!(
        styles,
        [
            ScalarStyle::Plain,
            ScalarStyle::DoubleQuoted,
            ScalarStyle::SingleQuoted,
            ScalarStyle::Block,
            ScalarStyle::Plain
        ]
    );
    assert_eq!(&source[document.comments[0].span.clone()], " comment");
    assert_eq!(document.comments[0].line, 1);
    let lines: Vec<_> = document.scalars.iter().map(|scalar| scalar.line).collect();
    assert_eq!(lines, [1, 2, 3, 4, 8]);
    assert!(
        document
            .scalars
            .iter()
            .all(|scalar| scalar.owner_indent == 0)
    );
}

#[test]
fn list_items_and_compact_maps() {
    let source = "list:\n- a\n- key: b\n  other: c\n- - d\n";
    let paths: Vec<_> = scan(source)
        .unwrap()
        .scalars
        .iter()
        .map(|scalar| additional_data(&scalar.path))
        .collect();
    assert_eq!(paths, ["list:", "list:key:", "list:other:", "list:"]);
}

#[test]
fn comments_of_the_reference_file_are_found() {
    let clear = scan(&reference("clear/08-comments.yaml")).unwrap();
    assert_eq!(clear.comments.len(), 8);

    let source = reference("encrypted/08-comments.enc.yaml");
    let encrypted = scan(&source).unwrap();
    // sops writes the two comments of the list as list items (`- ENC[…,type:comment]`), not as `#`
    // comments: 6 `#` comments plus 2 items.
    assert_eq!(encrypted.comments.len(), 6);
    for comment in &encrypted.comments {
        assert!(source[comment.span.clone()].starts_with("ENC[AES256_GCM,"));
        assert!(comment.candidate_paths.contains(&Vec::new()));
    }
    let comment_items = encrypted
        .scalars
        .iter()
        .filter(|scalar| source[scalar.span.clone()].ends_with(",type:comment]"))
        .count();
    assert_eq!(comment_items, 2);
}

#[test]
fn sops_section_runs_to_the_end_of_the_file() {
    let source = reference("encrypted/01-flat.enc.yaml");
    let span = scan(&source).unwrap().sops.unwrap();
    assert!(source[span.clone()].starts_with("sops:\n"));
    assert_eq!(span.end, source.len());
    assert!(
        scan(&reference("clear/01-flat.yaml"))
            .unwrap()
            .sops
            .is_none()
    );
}

#[test]
fn sops_section_in_the_middle_ends_at_the_next_key() {
    let source = "a: 1\nsops:\n    version: 3.13.3\nb: 2\n";
    let span = scan(source).unwrap().sops.unwrap();
    assert_eq!(&source[span], "sops:\n    version: 3.13.3\n");
}

#[test]
fn leading_document_marker_and_crlf_are_accepted() {
    let document = scan("---\r\na: 1\r\nb: two\r\n").unwrap();
    assert_eq!(document.scalars.len(), 2);
    assert_eq!(
        document.scalars[1].value,
        Some(ClearValue::Str("two".to_owned()))
    );
}

#[test]
fn unsupported_constructs_are_refused() {
    for source in [
        "a: &anchor 1\n",
        "a: *alias\n",
        "a: !tag 1\n",
        "a: {x: 1}\n",
        "a: [1, 2]\n",
        "- root list\n",
        "a: 1\n---\nb: 2\n",
        "? complex\n: key\n",
        "a:\n  <<: {}\n",
        "a: \"multi\n  line\"\n",
        "%YAML 1.2\n---\na: 1\n",
    ] {
        assert!(
            matches!(scan(source), Err(Error::Unsupported { .. })),
            "{source:?} gave {:?}",
            scan(source)
        );
    }
}

#[test]
fn syntax_errors_are_reported_with_their_line() {
    for (source, line) in [
        ("a: 1\n\tb: 2\n", 2),
        ("a: value\n  continued\n", 2),
        ("a: 1\nb: x: y\n", 2),
        ("a:\n  - 1\n  b: 2\n", 3),
    ] {
        match scan(source) {
            Err(Error::Parse {
                line: Some(found), ..
            }) => assert_eq!(found, line, "{source:?}"),
            other => panic!("{source:?} gave {other:?}"),
        }
    }
}

#[test]
fn block_indentation_indicator_is_relative_to_the_owner() {
    // Owner at column 4, indicator 2: the content starts at column 6.
    let source = "outer:\n    key: |2\n       lead\n      line\nnext: 1\n";
    let document = scan(source).unwrap();
    assert_eq!(
        document.scalars[0].value,
        Some(ClearValue::Str(" lead\nline\n".to_owned()))
    );
    let oracle: Value = yaml_serde::from_str(source).unwrap();
    assert_eq!(oracle["outer"]["key"].as_str(), Some(" lead\nline\n"));
}

#[test]
fn empty_document_is_an_error() {
    assert!(matches!(
        scan("# only a comment\n"),
        Err(Error::Parse { .. })
    ));
}

#[test]
fn empty_root_map() {
    let document = scan("# c\n{}  # none\n").unwrap();
    assert_eq!(document.empty_root, Some(4..15));
    assert!(document.scalars.is_empty());
    assert!(scan("{ }").unwrap().empty_root.is_some());
    // Nothing may follow it, and other roots are still refused.
    assert!(scan("{}\na: 1\n").is_err());
    assert!(matches!(scan("[]\n"), Err(Error::Unsupported { .. })));
    assert!(matches!(scan("a: 1\n").map(|d| d.empty_root), Ok(None)));
}

#[test]
fn rare_constructs_are_refused() {
    for source in [
        "a: 1\n...\n",
        "a: ? x\n",
        "a: @x\n",
        "a: `x\n",
        "sops: 1\nsops: 2\n",
        "a:\n  b: 1\n  - c\n",
    ] {
        assert!(scan(source).is_err(), "{source:?} was accepted");
    }
    assert!(matches!(scan("a: ? x\n"), Err(Error::Unsupported { .. })));
    for (source, line) in [
        ("a: @x\n", 1),
        ("sops: 1\nsops: 2\n", 2),
        ("a:\n  b: 1\n  - c\n", 3),
    ] {
        match scan(source) {
            Err(Error::Parse {
                line: Some(found), ..
            }) => assert_eq!(found, line, "{source:?}"),
            other => panic!("{source:?} gave {other:?}"),
        }
    }
}

#[test]
fn list_item_whose_value_is_on_the_next_line() {
    for source in ["list:\n-\n  a: 1\n", "list:\n- # note\n  a: 1\n"] {
        let document = scan(source).unwrap();
        let paths: Vec<_> = document
            .scalars
            .iter()
            .map(|scalar| additional_data(&scalar.path))
            .collect();
        assert_eq!(paths, ["list:a:"], "{source:?}");
        let oracle: Value = yaml_serde::from_str(source).unwrap();
        assert_eq!(oracle["list"][0]["a"].as_i64(), Some(1));
    }
    assert_eq!(scan("list:\n- # note\n  a: 1\n").unwrap().comments.len(), 1);
}

#[test]
fn trailing_comments_after_quoted_values_and_empty_collections() {
    let source = "a: \"x\" # one\nb: {} # two\nc: 'y' # three\n";
    let document = scan(source).unwrap();
    let comments: Vec<_> = document
        .comments
        .iter()
        .map(|comment| source[comment.span.clone()].trim())
        .collect();
    assert_eq!(comments, ["one", "two", "three"]);
}

#[test]
fn quoted_keys() {
    let source = "\"a b\": 1\n'c: d': 2\n";
    let paths: Vec<_> = scan(source)
        .unwrap()
        .scalars
        .iter()
        .map(|scalar| scalar.path.clone())
        .collect();
    assert_eq!(paths, [vec!["a b".to_owned()], vec!["c: d".to_owned()]]);
}

#[test]
fn empty_block_scalar() {
    let source = "a: |\nb: 1\n";
    let document = scan(source).unwrap();
    assert_eq!(
        document.scalars[0].value,
        Some(ClearValue::Str(String::new()))
    );
    assert_eq!(&source[document.scalars[0].span.clone()], "|");
    let oracle: Value = yaml_serde::from_str(source).unwrap();
    assert_eq!(oracle["a"].as_str(), Some(""));
}

#[test]
fn byte_order_mark_is_skipped() {
    let source = "\u{feff}a: 1\n";
    let document = scan(source).unwrap();
    assert_eq!(document.scalars[0].path, ["a"]);
    assert_eq!(&source[document.scalars[0].span.clone()], "1");
}

#[test]
fn map_value_on_the_line_after_its_key() {
    let source = "a:\n  plain value\nb: 1\n";
    let document = scan(source).unwrap();
    let paths: Vec<_> = document
        .scalars
        .iter()
        .map(|scalar| additional_data(&scalar.path))
        .collect();
    assert_eq!(paths, ["a:", "b:"]);
    let oracle: Value = yaml_serde::from_str(source).unwrap();
    assert_eq!(oracle["a"].as_str(), Some("plain value"));
}

/// As sops reads it: nothing is added to the value of a block that ends with the document.
#[test]
fn block_without_final_new_line() {
    for (source, expected) in [
        ("a: |\n  one\n  two", "one\ntwo"),
        ("a: |+\n  one", "one"),
        ("a: >\n  one\n  two", "one two"),
        ("a: |\n  one\n   ", "one\n "),
        ("a: |\n  one\n", "one\n"),
    ] {
        let document = scan(source).unwrap();
        assert_eq!(
            document.scalars[0].value,
            Some(ClearValue::Str(expected.to_owned())),
            "{source:?}"
        );
    }
}

/// They end a line for the YAML parser, not for the scanner.
#[test]
fn other_line_breaks_are_refused_outside_quotes() {
    for source in [
        "\r# note: \n",
        "# note\ra: 1\nb: 2\n",
        "# note\u{85}a: 1\nb: 2\n",
        "a: |\n    x\n  \u{2028}b:\n",
        "a: 1\n\u{feff}b: 2\n",
    ] {
        let error = scan(source).unwrap_err().to_string();
        assert!(
            error.contains("line break other than LF and CRLF"),
            "{source:?}: {error}"
        );
    }
    let document = scan("a: \"x\u{2028}y\"\r\nb: 1\r\n").unwrap();
    assert_eq!(document.scalars.len(), 2);
}

/// Only spaces and tabs separate the tokens of YAML.
#[test]
fn other_unicode_spaces_belong_to_the_values_and_keys() {
    let source = "a: x\u{a0}\nb\u{3000}: \u{2003}y\n";
    let document = scan(source).unwrap();
    assert_eq!(
        document.scalars[0].value,
        Some(ClearValue::Str("x\u{a0}".to_owned()))
    );
    assert_eq!(document.scalars[1].path, ["b\u{3000}"]);
    assert_eq!(
        document.scalars[1].value,
        Some(ClearValue::Str("\u{2003}y".to_owned()))
    );
}

/// The `sops` section, at the first column, could not follow it.
#[test]
fn indented_root_is_refused() {
    assert_eq!(
        scan("# note\n  a: 1\n  b: 2\n").unwrap_err().to_string(),
        "unsupported by sops-mini: indented document root (line 2)"
    );
}
