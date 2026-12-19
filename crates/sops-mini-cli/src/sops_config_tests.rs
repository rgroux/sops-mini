use std::path::Path;

use super::SopsConfig;

const CONFIG: &str = "
creation_rules:
  - path_regex: secrets/prod/.*\\.yaml$
    age: age1prod1, age1prod2
  - path_regex: \\.toml$
    hc_vault_transit_uri: https://vault:8200/v1/transit/keys/sops
  - age:
      - age1default
";

fn config() -> SopsConfig {
    SopsConfig::parse(CONFIG, Path::new("/repo/.sops.yaml")).unwrap()
}

#[test]
fn first_matching_rule_wins() {
    let config = config();
    assert_eq!(
        config
            .rule_for(Path::new("/repo/secrets/prod/db.yaml"))
            .unwrap()
            .age,
        ["age1prod1", "age1prod2"]
    );
    assert_eq!(
        config.rule_for(Path::new("/repo/app.toml")).unwrap().vault,
        ["https://vault:8200/v1/transit/keys/sops"]
    );
    assert_eq!(
        config.rule_for(Path::new("/repo/other.yaml")).unwrap().age,
        ["age1default"]
    );
}

#[test]
fn unsupported_rules_are_refused() {
    for rule in [
        "  - pgp: ABCDEF\n",
        "  - age: age1x\n    pgp: 5\n",
        "  - age: age1x\n    1: x\n",
        "  - age: age1x\n    encrypted_suffix: _secret\n",
        "  - age: age1x\n    unencrypted_suffix: _clear\n",
        "  - path_regex: '['\n    age: age1x\n",
        "  - path_regex: .*\n",
    ] {
        let text = format!("creation_rules:\n{rule}");
        assert!(
            SopsConfig::parse(&text, Path::new(".sops.yaml")).is_err(),
            "{rule}"
        );
    }
    let empty_services =
        "creation_rules:\n  - age: age1x\n    pgp: ''\n    kms: []\n    gcp_kms: ~\n";
    assert!(SopsConfig::parse(empty_services, Path::new(".sops.yaml")).is_ok());
}

#[test]
fn malformed_configurations_are_refused_with_the_file_name() {
    for (text, reason) in [
        ("creation_rules: [", "not valid YAML"),
        ("creation_rules: age1x\n", "`creation_rules` is not a list"),
        (
            "creation_rules:\n  - age1x\n",
            "a creation rule is not a map",
        ),
        (
            "creation_rules:\n  - age: [age1x, 3]\n",
            "`age` holds something else than text",
        ),
        (
            "creation_rules:\n  - age: {key: age1x}\n",
            "`age` is not text or a list",
        ),
        (
            "creation_rules:\n  - path_regex: 3\n    age: age1x\n",
            "`path_regex` is not text",
        ),
        (
            "creation_rules:\n  - age: age1x\n    key_groups: []\n",
            "`key_groups` in a creation rule is not supported",
        ),
        (
            "creation_rules:\n  - age: ' , '\n",
            "neither `age` nor `hc_vault_transit_uri`",
        ),
    ] {
        let error = SopsConfig::parse(text, Path::new("/repo/.sops.yaml"))
            .unwrap_err()
            .to_string();
        assert!(error.starts_with("/repo/.sops.yaml: "), "{error}");
        assert!(error.contains(reason), "{text}: {error}");
    }
}

#[test]
fn sops_unencrypted_suffix_and_other_sections_are_accepted() {
    let text = "stores:\n  yaml:\n    indent: 2\ncreation_rules:\n  - age: age1x\n    unencrypted_suffix: _unencrypted\n";
    let config = SopsConfig::parse(text, Path::new(".sops.yaml")).unwrap();
    assert_eq!(
        config.rule_for(Path::new("any.yaml")).unwrap().age,
        ["age1x"]
    );
}

#[test]
fn a_file_without_matching_rule_is_an_error() {
    for text in [
        "creation_rules:\n",
        "{}\n",
        "creation_rules:\n  - path_regex: ^prod/\n    age: age1x\n",
    ] {
        let config = SopsConfig::parse(text, Path::new("/repo/.sops.yaml")).unwrap();
        let error = config
            .rule_for(Path::new("/repo/dev.yaml"))
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "no creation rule of /repo/.sops.yaml matches /repo/dev.yaml"
        );
    }
}

#[test]
fn rules_match_the_path_relative_to_the_configuration() {
    let text = "creation_rules:\n  - path_regex: ^prod/\n    age: age1prod\n  - age: age1other\n";
    let config = SopsConfig::parse(text, Path::new("/repo/.sops.yaml")).unwrap();
    assert_eq!(
        config
            .rule_for(Path::new("/repo/prod/db.yaml"))
            .unwrap()
            .age,
        ["age1prod"]
    );
    // Relative to the configuration, `/elsewhere/prod/` does not start with `prod/`.
    assert_eq!(
        config
            .rule_for(Path::new("/elsewhere/prod/db.yaml"))
            .unwrap()
            .age,
        ["age1other"]
    );
}

#[test]
fn configuration_is_found_in_parent_directories() {
    let root = std::env::temp_dir().join(format!("sops-mini-config-test-{}", std::process::id()));
    let nested = root.join("a").join("b");
    std::fs::create_dir_all(&nested).unwrap();

    assert!(!super::find(&nested).is_some_and(|path| path.starts_with(&root)));

    // `.sops.yml` is accepted, and `.sops.yaml` wins when both are in the same directory.
    std::fs::write(
        root.join(".sops.yml"),
        "creation_rules:\n  - age: age1yml\n",
    )
    .unwrap();
    assert_eq!(super::find(&nested), Some(root.join(".sops.yml")));
    std::fs::write(
        root.join("a/.sops.yaml"),
        "creation_rules:\n  - age: age1yaml\n",
    )
    .unwrap();
    assert_eq!(super::find(&nested), Some(root.join("a/.sops.yaml")));

    let loaded = SopsConfig::load(&root.join("a/.sops.yaml")).unwrap();
    assert_eq!(
        loaded.rule_for(&nested.join("x.yaml")).unwrap().age,
        ["age1yaml"]
    );
    let missing = SopsConfig::load(&root.join("missing.yaml")).unwrap_err();
    assert!(missing.to_string().contains("missing.yaml"));

    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn one_regex_rule_is_kept_for_new_files() {
    let text = "creation_rules:\n  - age: age1x\n    encrypted_regex: ^(password|token)$\n  - age: age1y\n    unencrypted_regex: ^host$\n    path_regex: other\n";
    let config = SopsConfig::parse(text, Path::new("/repo/.sops.yaml")).unwrap();
    let rule = config.rule_for(Path::new("/repo/a.yaml")).unwrap();
    assert_eq!(rule.encrypted_regex.as_deref(), Some("^(password|token)$"));
    assert_eq!(rule.unencrypted_regex, None);
    let rule = config.rule_for(Path::new("/repo/other.yaml")).unwrap();
    assert_eq!(rule.encrypted_regex.as_deref(), Some("^(password|token)$"));
    let text =
        "creation_rules:\n  - path_regex: other\n    age: age1y\n    unencrypted_regex: ^host$\n";
    let config = SopsConfig::parse(text, Path::new("/repo/.sops.yaml")).unwrap();
    let rule = config.rule_for(Path::new("/repo/other.yaml")).unwrap();
    assert_eq!(rule.unencrypted_regex.as_deref(), Some("^host$"));
}

#[test]
fn several_or_invalid_rules_are_refused() {
    for (rule, reason) in [
        (
            "    unencrypted_suffix: _unencrypted\n    encrypted_regex: a\n",
            "more than one",
        ),
        (
            "    encrypted_regex: a\n    unencrypted_regex: b\n",
            "more than one",
        ),
        ("    encrypted_regex: \"(\"\n", "invalid encrypted_regex"),
        (
            "    unencrypted_regex: 3\n",
            "`unencrypted_regex` is not text",
        ),
    ] {
        let text = format!("creation_rules:\n  - age: age1x\n{rule}");
        let error = SopsConfig::parse(&text, Path::new(".sops.yaml"))
            .unwrap_err()
            .to_string();
        assert!(error.contains(reason), "{rule}: {error}");
    }
}
