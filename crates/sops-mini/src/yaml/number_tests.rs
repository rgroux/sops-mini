use super::read;
use crate::format::value_type::ClearValue;

/// The expected values are those of sops 3.13.3.
#[test]
fn numbers_are_read_like_sops() {
    for (token, expected) in [
        ("0644", 420),
        ("010", 8),
        ("00", 0),
        ("-010", -8),
        ("+010", 8),
        ("0o17", 15),
        ("0O17", 15),
        ("0X1F", 31),
        ("0x1_F", 31),
        ("0x_1", 1),
        ("0B11", 3),
        ("0b1_1", 3),
        ("1_000", 1000),
        ("1__0", 10),
        ("1_", 1),
        ("0_7", 7),
        ("-_5", -5),
        ("0777777777777777777777", i128::from(i64::MAX)),
        ("-9223372036854775808", i128::from(i64::MIN)),
    ] {
        assert_eq!(read(token), Some(ClearValue::Int(expected)), "{token}");
    }
    for (token, expected) in [
        ("0864", 864.0),
        ("-0864", -864.0),
        ("09", 9.0),
        ("0_8", 8.0),
        ("1_000.5", 1000.5),
        ("1.5_0", 1.5),
        ("1._5", 1.5),
        ("1_e3", 1000.0),
        ("1e1_0", 1e10),
        ("02000000000000000000000", 2e21),
    ] {
        assert_eq!(read(token), Some(ClearValue::Float(expected)), "{token}");
    }
}

#[test]
fn other_texts_are_not_numbers() {
    for token in [
        "",
        "_1",
        "0x",
        "0o8",
        "0b2",
        "0b",
        "1e",
        "1e+",
        "+",
        "-",
        "--1",
        "+-1",
        "0+1",
        "0x-1",
        "1.2.3",
        "1:30",
        "2020-01-01",
        "12a",
        "1e400",
        "-.inf",
        "0x1p4",
        "+_",
        // Above 64 signed bits: an error for sops.
        "01777777777777777777777",
    ] {
        assert_eq!(read(token), None, "{token}");
    }
}
