use super::age_keys;

#[test]
fn keys_are_found_in_files_and_lists() {
    let file = "# created: 2026-12-15\n# public key: age1xyz\nAGE-SECRET-KEY-1AAA\n\nAGE-SECRET-KEY-PQ-1BBB\n";
    assert_eq!(
        age_keys(file),
        ["AGE-SECRET-KEY-1AAA", "AGE-SECRET-KEY-PQ-1BBB"]
    );
    assert_eq!(
        age_keys("AGE-SECRET-KEY-1AAA AGE-SECRET-KEY-1CCC"),
        ["AGE-SECRET-KEY-1AAA", "AGE-SECRET-KEY-1CCC"]
    );
    assert_eq!(
        age_keys("# AGE-SECRET-KEY-1COMMENTED\n"),
        Vec::<String>::new()
    );
}
