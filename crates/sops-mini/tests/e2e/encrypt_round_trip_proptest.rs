//! Property test: any document `yaml_serde` writes (nested maps and lists of strings, integers, floats,
//! booleans, nulls) encrypts and decrypts back to the same values.

use proptest::prelude::*;
use sops_mini::{Format, Identities, Options, Recipients, decrypt, encrypt};
use yaml_serde::{Mapping, Value};

use crate::support::{identities, recipient};

fn scalar() -> impl Strategy<Value = Value> {
    prop_oneof![
        any::<String>().prop_map(Value::String),
        "[ -~\\n]{0,40}".prop_map(Value::String),
        any::<i64>().prop_map(Value::from),
        any::<f64>()
            .prop_filter("finite", |number| number.is_finite())
            .prop_map(Value::from),
        any::<bool>().prop_map(Value::Bool),
        Just(Value::Null),
    ]
}

fn value() -> impl Strategy<Value = Value> {
    scalar().prop_recursive(3, 24, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 1..4).prop_map(Value::Sequence),
            prop::collection::vec(("[a-z_]{1,8}", inner), 1..4).prop_map(|entries| {
                Value::Mapping(
                    entries
                        .into_iter()
                        .map(|(key, value)| (Value::String(key), value))
                        .collect(),
                )
            }),
        ]
    })
}

fn document() -> impl Strategy<Value = Value> {
    prop::collection::vec(("[a-z_]{1,8}", value()), 1..5).prop_map(|entries| {
        let mut mapping = Mapping::new();
        for (key, value) in entries {
            // `sops` at the root would be read as metadata.
            if key != "sops" {
                mapping.insert(Value::String(key), value);
            }
        }
        Value::Mapping(mapping)
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn encrypt_round_trip_proptest(document in document()) {
        let Value::Mapping(mapping) = &document else { unreachable!() };
        prop_assume!(!mapping.is_empty());
        let clear = yaml_serde::to_string(&document).unwrap();
        let recipients = Recipients::new().with_age(recipient("age-classic-1"));
        let encrypted = encrypt(&clear, Format::Yaml, &recipients, &Identities::new(), &Options::new())
            .map_err(|error| TestCaseError::fail(format!("{error}\n{clear}")))?;
        let decrypted = decrypt(&encrypted, Format::Yaml, &identities("age-classic-1")).unwrap();
        let read_back: Value = yaml_serde::from_str(&decrypted).unwrap();
        prop_assert_eq!(read_back, document, "{}", clear);
    }
}
