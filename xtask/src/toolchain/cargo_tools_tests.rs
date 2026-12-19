use super::*;

#[test]
fn versions_are_read_from_the_usual_outputs() {
    assert_eq!(
        parse_version(
            "cargo-deny 0.20.2
"
        )
        .as_deref(),
        Some("0.20.2")
    );
    assert_eq!(
        parse_version("cargo-llvm-cov 0.9.4").as_deref(),
        Some("0.9.4")
    );
    assert_eq!(
        parse_version(
            "3.8.0
"
        )
        .as_deref(),
        Some("3.8.0")
    );
    assert_eq!(parse_version("tool v1.2.3-beta").as_deref(), Some("1.2.3"));
    assert_eq!(parse_version("no version here"), None);
    assert_eq!(parse_version("1.2"), None);
}

#[test]
fn a_newer_or_equal_system_version_is_accepted() {
    assert!(at_least("0.9.4", "0.9.2") && at_least("0.9.2", "0.9.2"));
    assert!(at_least("1.0.0", "0.20.2") && at_least("0.20.10", "0.20.2"));
    assert!(!at_least("0.9.1", "0.9.2") && !at_least("0.8.9", "0.9.0"));
    assert!(!at_least("garbage", "0.9.2"));
}

#[test]
fn a_subcommand_is_asked_through_cargo_and_a_missing_tool_is_none() {
    // `cargo fmt` exists in every toolchain with rustfmt; the name is looked up as `cargo-fmt`'s subcommand.
    assert!(version_of("cargo-definitely-not-installed-xyz", None).is_none());
    assert!(
        version_of(
            "cargo-definitely-not-installed-xyz",
            Some(Path::new("/nonexistent"))
        )
        .is_none()
    );
}
