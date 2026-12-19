use super::{format_unix_seconds, now};

#[test]
fn known_dates() {
    for (seconds, text) in [
        (0, "1970-01-01T00:00:00Z"),
        (951_782_400, "2000-02-29T00:00:00Z"),
        (1_709_164_800, "2024-02-29T00:00:00Z"),
        (1_797_291_624, "2026-12-14T23:40:24Z"),
        (4_102_444_799, "2099-12-31T23:59:59Z"),
        (4_107_542_400, "2100-03-01T00:00:00Z"),
    ] {
        assert_eq!(format_unix_seconds(seconds), text);
    }
}

#[test]
fn now_has_the_sops_shape() {
    let text = now();
    assert_eq!(text.len(), 20);
    assert!(text.ends_with('Z'));
    assert_eq!(&text[10..11], "T");
}
