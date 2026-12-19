//! Files with several recipients open with any of their keys.

use sops_mini::{Format, decrypt};

use crate::support::{encrypted, identities};

#[test]
fn decrypt_with_each_recipient() {
    for (case, keys) in [
        ("11-two-recipients", ["age-classic-1", "age-classic-2"]),
        ("14-two-pq", ["age-pq-1", "age-pq-2"]),
        ("15-mixed", ["age-classic-1", "age-pq-1"]),
        ("16-rotated-add", ["age-classic-1", "age-classic-2"]),
    ] {
        let first = decrypt(&encrypted(case), Format::Yaml, &identities(keys[0])).unwrap();
        let second = decrypt(&encrypted(case), Format::Yaml, &identities(keys[1])).unwrap();
        assert_eq!(first, second, "{case}");
    }
}
