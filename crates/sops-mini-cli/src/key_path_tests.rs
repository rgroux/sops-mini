use super::{KeyPath, Step};

fn key(name: &str) -> Step {
    Step::Key(name.to_owned())
}

#[test]
fn dotted_and_sops_paths() {
    let expected = vec![key("a"), key("b"), Step::Index(0), Step::Index(2), key("c")];
    for text in ["a.b[0][2].c", r#"["a"]["b"][0][2]["c"]"#] {
        assert_eq!(KeyPath::parse(text).unwrap().steps, expected, "{text}");
    }
    assert_eq!(
        KeyPath::parse(r#"["a.b"]["say \"hi\""]"#).unwrap().steps,
        vec![key("a.b"), key("say \"hi\"")]
    );
    assert_eq!(
        KeyPath::parse("a.b[0][2].c").unwrap().to_string(),
        "a.b[0][2].c"
    );
}

#[test]
fn invalid_paths() {
    for text in [
        "",
        "a..b",
        ".a",
        "a[x]",
        "a[0",
        "a[-1]",
        "[0]",
        r#"["a"#,
        r#"["a"]x"#,
        "a[0]b",
        r#"["a\x"]"#,
    ] {
        assert!(KeyPath::parse(text).is_err(), "{text}");
    }
}
