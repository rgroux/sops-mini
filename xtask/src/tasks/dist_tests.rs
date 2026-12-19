use super::{check_label, workspace_version};

#[test]
fn pre_release_labels() {
    assert!(check_label("dev.20261219.abc1234").is_ok());
    for label in ["", "dev-1", "dev~1", "dev 1", "dév"] {
        assert!(check_label(label).is_err(), "{label:?}");
    }
}

#[test]
fn version_of_the_workspace() {
    let version = workspace_version().unwrap();
    assert_eq!(version.split('.').count(), 3, "{version}");
}
