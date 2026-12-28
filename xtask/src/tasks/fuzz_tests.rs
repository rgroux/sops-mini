use super::*;

#[test]
fn every_target_by_default_else_the_ones_named() {
    let names = |words: &[&str]| -> Vec<&str> {
        select(words.iter().copied())
            .unwrap()
            .iter()
            .map(|target| target.name)
            .collect()
    };
    assert_eq!(names(&[]), ["decrypt", "round_trip", "edit"]);
    assert_eq!(names(&["edit", "decrypt"]), ["edit", "decrypt"]);
    let error = select(["other"].into_iter()).err().unwrap().to_string();
    assert_eq!(error, "unknown target \"other\": decrypt, round_trip, edit");
}

#[test]
fn targets_and_seeds_exist() {
    for target in TARGETS {
        let source = format!("tests/fuzz/fuzz_targets/{}.rs", target.name);
        assert!(root().join(&source).is_file(), "{source}");
        for directory in seeds(&root(), target) {
            assert!(directory.is_dir(), "{}", directory.display());
        }
    }
}
