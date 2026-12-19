use super::glob_regex;

#[test]
fn patterns_match_like_a_shell_with_globstar() {
    let cases = [
        ("secrets/*.yaml", "secrets/a.yaml", true),
        ("secrets/*.yaml", "secrets/sub/a.yaml", false),
        ("secrets/**/*.yaml", "secrets/a.yaml", true),
        ("secrets/**/*.yaml", "secrets/x/y/a.yaml", true),
        ("secrets/**/*.yaml", "other/a.yaml", false),
        ("**/*.json", "a.json", true),
        ("**/*.json", "deep/er/a.json", true),
        ("./*.toml", "a.toml", true),
        ("secrets/**", "secrets/a/b", true),
        ("s?.yaml", "s1.yaml", true),
        ("s?.yaml", "s12.yaml", false),
        ("a.b*", "aXb", false),
        ("(x)/*.yaml", "(x)/a.yaml", true),
    ];
    for (pattern, path, expected) in cases {
        assert_eq!(
            glob_regex(pattern).unwrap().is_match(path),
            expected,
            "{pattern} {path}"
        );
    }
}
