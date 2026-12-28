//! Unit tests of `value_type.rs`. Expected texts come from the reference files written by sops 3.13.3.

use super::{ClearValue, ValueType, format_float};

#[test]
fn floats_are_written_like_go() {
    // (value, text encrypted by sops)
    for (number, text) in [
        (2.75, "2.75"),
        (1.0, "1"),
        (0.1, "0.1"),
        (-2.5, "-2.5"),
        (1e10, "10000000000"),
        (1.5e-7, "0.00000015"),
        (f64::NAN, "NaN"),
        (f64::INFINITY, "+Inf"),
        (f64::NEG_INFINITY, "-Inf"),
    ] {
        assert_eq!(format_float(number), text);
    }
}

#[test]
fn largest_float_has_309_digits() {
    // Matches the length of `float_large` in reference file 04-types.
    assert_eq!(format_float(1.797_693_134_862_315_7e308).len(), 309);
}

#[test]
fn plaintext_of_each_type() {
    assert_eq!(
        &*ClearValue::Str("hello".to_owned()).to_plaintext(),
        b"hello"
    );
    assert_eq!(&*ClearValue::Int(-7).to_plaintext(), b"-7");
    assert_eq!(
        &*ClearValue::Int(9_007_199_254_740_993).to_plaintext(),
        b"9007199254740993"
    );
    assert_eq!(&*ClearValue::Bool(false).to_plaintext(), b"False");
    assert_eq!(&*ClearValue::Bool(true).to_plaintext(), b"True");
    assert_eq!(&*ClearValue::Float(1.0).to_plaintext(), b"1");
}

#[test]
fn plaintext_round_trips() {
    for value in [
        ClearValue::Str("élève 🔐".to_owned()),
        ClearValue::Int(i128::from(u64::MAX)),
        ClearValue::Float(1.5e-7),
        ClearValue::Bool(true),
    ] {
        let read = ClearValue::from_plaintext(value.value_type(), &value.to_plaintext()).unwrap();
        assert_eq!(read, value);
    }
}

#[test]
fn go_boolean_spellings_are_read() {
    for text in ["1", "t", "T", "true", "TRUE", "True"] {
        assert_eq!(
            ClearValue::from_plaintext(ValueType::Bool, text.as_bytes()).unwrap(),
            ClearValue::Bool(true)
        );
    }
    assert!(ClearValue::from_plaintext(ValueType::Bool, b"yes").is_err());
}

#[test]
fn invalid_plaintext_is_rejected() {
    assert!(ClearValue::from_plaintext(ValueType::Int, b"4.2").is_err());
    assert!(ClearValue::from_plaintext(ValueType::Float, b"abc").is_err());
    assert!(ClearValue::from_plaintext(ValueType::Str, &[0xff, 0xfe]).is_err());
}

#[test]
fn type_names_round_trip() {
    for value_type in [
        ValueType::Str,
        ValueType::Int,
        ValueType::Float,
        ValueType::Bool,
        ValueType::Comment,
        ValueType::Time,
        ValueType::Datetime,
    ] {
        assert_eq!(ValueType::from_name(value_type.name()), Some(value_type));
    }
    assert_eq!(ValueType::from_name("binary"), None);
}

#[test]
fn debug_never_shows_the_value() {
    let shown = format!("{:?}", ClearValue::Str("s3cret".to_owned()));
    assert!(!shown.contains("s3cret"));
}
