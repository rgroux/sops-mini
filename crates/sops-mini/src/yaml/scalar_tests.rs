use super::{
    Token, decode, decode_block, decode_key, double_quoted_end, plain_token, rest_of_line,
    single_quoted_end,
};
use crate::Error;
use crate::format::value_type::ClearValue;

#[test]
fn quoted_tokens_end_after_their_closing_quote() {
    assert_eq!(double_quoted_end(r#"a: "x\"y" # c"#, 3), Some(9));
    assert_eq!(double_quoted_end(r#"a: "open"#, 3), None);
    assert_eq!(single_quoted_end("a: 'it''s' # c", 3), Some(10));
    assert_eq!(single_quoted_end("a: 'open", 3), None);
}

#[test]
fn plain_tokens_stop_at_a_comment() {
    assert_eq!(
        plain_token("a: b c  # note", 3),
        Token {
            end: 6,
            comment: Some(8)
        }
    );
    // `#` glued to a word is part of the value.
    assert_eq!(
        plain_token("a: b#c", 3),
        Token {
            end: 6,
            comment: None
        }
    );
}

#[test]
fn only_blanks_or_a_comment_may_follow_a_value() {
    assert_eq!(rest_of_line("a: 'x'   ", 6, 1).unwrap(), None);
    assert_eq!(rest_of_line("a: 'x' # c", 6, 1).unwrap(), Some(7));
    for line in ["a: 'x'y", "a: 'x'#c"] {
        assert!(matches!(
            rest_of_line(line, 6, 4),
            Err(Error::Parse { line: Some(4), .. })
        ));
    }
}

#[test]
fn scalars_are_decoded_by_yaml_rules() {
    assert!(decode("~", 1).unwrap().is_none());
    assert_eq!(decode("true", 1).unwrap(), Some(ClearValue::Bool(true)));
    assert_eq!(decode("-12", 1).unwrap(), Some(ClearValue::Int(-12)));
    assert_eq!(
        decode("18446744073709551615", 1).unwrap(),
        Some(ClearValue::Int(i128::from(u64::MAX)))
    );
    assert_eq!(decode("1.5", 1).unwrap(), Some(ClearValue::Float(1.5)));
    assert_eq!(
        decode("'x'", 1).unwrap(),
        Some(ClearValue::Str("x".to_owned()))
    );
}

#[test]
fn invalid_or_unsupported_scalars_are_refused_without_their_text() {
    assert!(matches!(
        decode("\"open", 2),
        Err(Error::Parse { line: Some(2), .. })
    ));
    assert!(matches!(
        decode("!secret x", 3),
        Err(Error::Unsupported { what }) if what == "YAML tag (line 3)"
    ));
    assert!(matches!(
        decode("[a, b]", 5),
        Err(Error::Parse { line: Some(5), reason, .. }) if reason.contains("collection")
    ));
    assert!(matches!(
        decode_key("\"open", 6),
        Err(Error::Parse { line: Some(6), .. })
    ));
    assert_eq!(decode_key("'a b'", 6).unwrap(), "a b");
}

#[test]
fn block_scalars_follow_chomping_rules() {
    assert_eq!(
        decode_block("|", "  one\n  two\n", 1).unwrap(),
        ClearValue::Str("one\ntwo\n".to_owned())
    );
    assert_eq!(
        decode_block(">-", "  one\n  two\n", 1).unwrap(),
        ClearValue::Str("one two".to_owned())
    );
    // An invalid header, and a header that does not give text.
    assert!(decode_block("|x", "  one\n", 7).is_err());
    assert!(decode_block("", "  - a\n", 8).is_err());
}
