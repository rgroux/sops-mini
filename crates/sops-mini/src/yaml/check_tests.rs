use yaml_serde::Value;

use super::same_values;
use crate::Error;
use crate::format::value_type::ClearValue;
use crate::yaml::document::Document;
use crate::yaml::scanner::scan;

const SOURCE: &str = "a: x\n8080: 1\nb:\n  - .nan\n  - ~\n  - c: true\nd:\n";

fn check(change: impl FnOnce(&mut Document)) -> Result<(), Error> {
    let mut document = scan(SOURCE).unwrap();
    change(&mut document);
    let parsed: Value = yaml_serde::from_str(SOURCE).unwrap();
    same_values(&document, &parsed)
}

#[test]
fn a_scan_that_agrees_is_accepted() {
    assert_eq!(check(|_| ()), Ok(()));
}

#[test]
fn any_difference_is_refused() {
    let refused = |change: fn(&mut Document), line: usize| {
        let error = check(change).unwrap_err().to_string();
        assert!(error.ends_with(&format!("(line {line})")), "{error}");
        assert!(!error.contains('x'), "{error}");
    };
    // Another text, another type, another key, a value missed, a value too many.
    refused(
        |document| document.scalars[0].value = Some(ClearValue::Str("y".to_owned())),
        1,
    );
    refused(
        |document| document.scalars[1].value = Some(ClearValue::Str("1".to_owned())),
        2,
    );
    refused(
        |document| document.scalars[0].path = vec!["z".to_owned()],
        1,
    );
    refused(|document| document.scalars[0].path.push("z".to_owned()), 1);
    refused(
        |document| {
            document.scalars.remove(0);
        },
        2,
    );
    refused(
        |document| {
            document.scalars.pop();
        },
        1,
    );
    refused(
        |document| {
            let mut extra = scan("extra: 1\n").unwrap();
            document.scalars.append(&mut extra.scalars);
        },
        1,
    );
}
