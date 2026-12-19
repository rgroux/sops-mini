//! Unit tests of `metadata.rs`, and of the shared metadata reader through YAML.

use super::{parse, render};
use crate::Error;
use crate::format::rules::DEFAULT_UNENCRYPTED_SUFFIX;
use crate::test_support::reference;

fn section(file: &str) -> String {
    let document = reference(&format!("encrypted/{file}.enc.yaml"));
    let start = document.find("\nsops:\n").unwrap() + 1;
    document[start..].to_owned()
}

#[test]
fn reference_metadata_is_read() {
    let metadata = parse(&section("11-two-recipients")).unwrap();
    assert_eq!(metadata.age.len(), 2);
    assert!(metadata.age[0].recipient.starts_with("age1"));
    assert!(
        metadata.age[0]
            .enc
            .starts_with("-----BEGIN AGE ENCRYPTED FILE-----")
    );
    assert_eq!(metadata.lastmodified.len(), 20);
    assert!(metadata.mac.starts_with("ENC[AES256_GCM,"));
    assert_eq!(
        metadata.rules.unencrypted_suffix.as_deref(),
        Some("_unencrypted")
    );
    assert_eq!(metadata.version, "3.13.3");
    assert!(!metadata.rules.mac_only_encrypted);
}

#[test]
fn default_suffix_when_absent() {
    let text = "sops:\n  lastmodified: \"2026-01-01T00:00:00Z\"\n  mac: ENC[x]\n  version: 3.7\n";
    let metadata = parse(text).unwrap();
    assert_eq!(metadata.rules.unencrypted_suffix, None);
    // Without any rule field, values read like the default suffix of sops.
    assert!(
        !metadata
            .rules
            .is_encrypted(&[format!("key{DEFAULT_UNENCRYPTED_SUFFIX}")])
    );
    assert_eq!(metadata.version, "3.7");
}

#[test]
fn empty_lists_of_other_services_are_accepted() {
    let text = "sops:\n  kms: []\n  pgp: []\n  lastmodified: x\n  mac: y\n";
    assert!(parse(text).is_ok());
    let text = "sops:\n  kms: null\n  azure_kv: {}\n  age: null\n  lastmodified: x\n  mac: y\n";
    assert_eq!(parse(text).unwrap().age, Vec::new());
}

#[test]
fn malformed_key_lists_are_corrupted() {
    for field in ["age: x", "hc_vault: 1", "gcp_kms: x"] {
        let text = format!("sops:\n  {field}\n  lastmodified: x\n  mac: y\n");
        assert!(
            matches!(
                parse(&text),
                Err(Error::Corrupted { .. } | Error::Unsupported { .. })
            ),
            "{field}"
        );
    }
    let text = "sops:\n  age: x\n  lastmodified: x\n  mac: y\n";
    assert!(
        parse(text)
            .unwrap_err()
            .to_string()
            .contains("`age` is not a list")
    );
}

#[test]
fn unsupported_metadata_is_refused() {
    for (field, what) in [
        ("pgp:\n    - fp: ABC", "`pgp` keys"),
        ("kms:\n    - arn: x", "`kms` keys"),
        (
            "encrypted_suffix: _secret",
            "partial encryption rule `encrypted_suffix`",
        ),
        (
            "unencrypted_comment_regex: ^x",
            "partial encryption rule `unencrypted_comment_regex`",
        ),
        ("key_groups: []", "Shamir key groups"),
        ("future_field: 1", "metadata field `future_field`"),
    ] {
        let text = format!("sops:\n  {field}\n  lastmodified: x\n  mac: y\n");
        assert_eq!(
            parse(&text),
            Err(Error::Unsupported {
                what: what.to_owned()
            })
        );
    }
}

#[test]
fn missing_mac_is_corrupted() {
    assert!(matches!(
        parse("sops:\n  lastmodified: x\n"),
        Err(Error::Corrupted { .. })
    ));
}

#[test]
fn regex_rules_are_read_and_written_back() {
    let base =
        "sops:\n  lastmodified: \"2026-01-01T00:00:00Z\"\n  mac: ENC[x]\n  version: 3.13.3\n";
    for (field, pattern) in [
        ("encrypted_regex", "^(password|token)$"),
        ("unencrypted_regex", "^host$"),
    ] {
        let text = format!("{base}  {field}: \"{pattern}\"\n");
        let metadata = parse(&text).unwrap();
        assert_eq!(metadata.rules.unencrypted_suffix, None, "{field}");
        let rendered = render(&metadata);
        assert!(
            rendered.contains(&format!("    {field}: \"{pattern}\"\n")),
            "{rendered}"
        );
        assert!(!rendered.contains("unencrypted_suffix"), "{rendered}");
        assert_eq!(parse(&rendered).unwrap(), metadata, "{field}");
    }
}

#[test]
fn several_or_invalid_rules_are_refused() {
    let base = "sops:\n  lastmodified: \"2026-01-01T00:00:00Z\"\n  mac: ENC[x]\n";
    for rules in [
        "  unencrypted_suffix: _unencrypted\n  encrypted_regex: a\n",
        "  encrypted_regex: a\n  unencrypted_regex: b\n",
        "  encrypted_regex: \"(\"\n",
    ] {
        assert!(
            matches!(
                parse(&format!("{base}{rules}")),
                Err(Error::Corrupted { .. })
            ),
            "{rules}"
        );
    }
    assert!(matches!(
        parse(&format!("{base}  encrypted_suffix: _secret\n")),
        Err(Error::Unsupported { .. })
    ));
}

#[test]
fn reference_section_is_written_back_as_sops_writes_it() {
    let original = section("11-two-recipients");
    let metadata = parse(&original).unwrap();
    assert_eq!(render(&metadata), original);
}
