//! Robustness (fuzzing on stable Rust): whatever the input, `decrypt` and `recipients` return a result,
//! never panic. Inputs: arbitrary text, YAML-like token soups, random edits of files written by sops
//! (YAML, JSON and binary).
//! Raise `PROPTEST_CASES` for a longer run.

use proptest::prelude::*;
use sops_mini::{Format, decrypt, recipients};

use crate::support::{CASES, encrypted, identities, reference};

/// JSON and binary files written by sops, mutated like the YAML ones.
const JSON_CASES: [&str; 3] = ["json-01-types", "json-02-nested", "json-06-age-and-vault"];
const BINARY_CASES: [&str; 2] = ["binary-01-bytes", "binary-03-pq"];

/// Pieces that exercise the scanner: indentation, keys, list items, quotes, blocks, flow, comments,
/// anchors, encrypted values.
const TOKENS: [&str; 30] = [
    "\n",
    " ",
    "  ",
    "    ",
    "\t",
    "-",
    "- ",
    ":",
    ": ",
    "key",
    "sops",
    "#",
    " # c",
    "'",
    "\"",
    "\\",
    "|",
    ">",
    "|-",
    "|2",
    "{",
    "}",
    "[",
    "]",
    "&a",
    "*a",
    "!t",
    "---",
    "ENC[AES256_GCM,data:",
    "é",
];

fn token_soup() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(&TOKENS[..]), 0..60)
        .prop_map(|tokens| tokens.concat())
}

/// Every encrypted reference file, YAML and JSON.
fn reference_files() -> Vec<String> {
    CASES
        .iter()
        .map(|case| encrypted(case))
        .chain(
            JSON_CASES
                .iter()
                .map(|case| reference(&format!("encrypted/{case}.enc.json"))),
        )
        .chain(
            BINARY_CASES
                .iter()
                .map(|case| reference(&format!("encrypted/{case}.enc"))),
        )
        .collect()
}

/// A reference file with up to four random edits (delete, insert or replace a character).
fn mutated_reference() -> impl Strategy<Value = String> {
    (
        prop::sample::select(reference_files()),
        prop::collection::vec((any::<prop::sample::Index>(), 0..3_u8, any::<char>()), 1..5),
    )
        .prop_map(|(file, edits)| {
            let mut characters: Vec<char> = file.chars().collect();
            for (position, kind, character) in edits {
                if characters.is_empty() {
                    break;
                }
                let index = position.index(characters.len());
                match kind {
                    0 => {
                        characters.remove(index);
                    }
                    1 => characters.insert(index, character),
                    _ => characters[index] = character,
                }
            }
            characters.into_iter().collect()
        })
}

fn exercise(input: &str) {
    let key = identities("age-classic-1");
    for format in [Format::Yaml, Format::Toml, Format::Json, Format::Binary] {
        let _ = decrypt(input, format, &key);
        let _ = recipients(input, format);
    }
    #[cfg(feature = "json")]
    let _ = sops_mini::decrypt_binary(input, &key);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn decrypt_never_panics_on_text(input in any::<String>()) {
        exercise(&input);
    }

    #[test]
    fn decrypt_never_panics_on_token_soup(input in token_soup()) {
        exercise(&input);
    }

    #[test]
    fn decrypt_never_panics_on_mutated_files(input in mutated_reference()) {
        exercise(&input);
    }
}
