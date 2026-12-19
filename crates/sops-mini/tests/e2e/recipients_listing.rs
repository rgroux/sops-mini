//! Recipients are listed without any key.

use sops_mini::{Format, recipients};

use crate::support::{encrypted, recipient};

#[test]
fn recipients_listing() {
    let listed = recipients(&encrypted("15-mixed"), Format::Yaml).unwrap();
    assert_eq!(
        listed.age(),
        [recipient("age-classic-1"), recipient("age-pq-1")]
    );
    assert_eq!(listed.vault(), []);
}
