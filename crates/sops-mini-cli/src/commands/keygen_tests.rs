use super::{entry, generate};

#[test]
fn an_entry_never_joins_the_last_line_of_the_file() {
    let new = "# public key: age1x\nAGE-SECRET-KEY-1X\n";
    for (existing, separator) in [
        (None, ""),
        (Some(""), ""),
        (Some("AGE-SECRET-KEY-1A\n"), "\n"),
        (Some("AGE-SECRET-KEY-1A"), "\n\n"),
    ] {
        assert_eq!(
            entry(existing, "AGE-SECRET-KEY-1X", "age1x").as_str(),
            format!("{separator}{new}"),
            "{existing:?}"
        );
    }
}

#[test]
fn both_kinds_of_keys() {
    let (secret, public) = generate(true);
    assert!(secret.starts_with("AGE-SECRET-KEY-1"));
    assert!(public.starts_with("age1") && !public.starts_with("age1pq1"));
    let (secret, public) = generate(false);
    assert!(secret.starts_with("AGE-SECRET-KEY-PQ-1"));
    assert!(public.starts_with("age1pq1"));
}
