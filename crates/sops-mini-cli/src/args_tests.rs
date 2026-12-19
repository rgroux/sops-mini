use std::ffi::OsString;

use super::{CommandName, HELP, Parsed, parse};

fn run(arguments: &[&str]) -> Result<Parsed, String> {
    parse(arguments.iter().map(OsString::from))
}

#[test]
fn encrypt_with_recipients() {
    let Ok(Parsed::Run(arguments)) = run(&[
        "encrypt",
        "--age",
        "age1a, age1b",
        "--age=age1c",
        "-i",
        "s.yaml",
    ]) else {
        panic!("not parsed");
    };
    assert_eq!(arguments.command, CommandName::Encrypt);
    assert_eq!(arguments.age, ["age1a", "age1b", "age1c"]);
    assert!(arguments.in_place);
    assert_eq!(arguments.file.to_str(), Some("s.yaml"));
}

#[test]
fn help_and_version() {
    assert_eq!(run(&["--help"]), Ok(Parsed::Help));
    assert_eq!(run(&[]), Ok(Parsed::Help));
    assert_eq!(run(&["decrypt", "-V"]), Ok(Parsed::Version));
}

#[test]
fn errors() {
    assert!(run(&["-i"]).unwrap_err().contains("missing command"));
    assert!(run(&["decrypt"]).unwrap_err().contains("missing file"));
    assert!(
        run(&["rotate", "f"])
            .unwrap_err()
            .contains("unknown command")
    );
    assert!(
        run(&["decrypt", "--age", "x", "f"])
            .unwrap_err()
            .contains("--age")
    );
    assert!(
        run(&["edit", "-i", "f"])
            .unwrap_err()
            .contains("--in-place")
    );
    assert!(run(&["encrypt", "-y", "f"]).unwrap_err().contains("--yes"));
    assert!(run(&["decrypt", "--bogus", "f"]).is_err());
    assert!(run(&["decrypt", "a", "b"]).is_err());
}

#[test]
fn encryption_rules_for_new_files() {
    let Ok(Parsed::Run(arguments)) = run(&["encrypt", "--encrypted-regex", "^password$", "s.yaml"])
    else {
        panic!("not parsed");
    };
    assert_eq!(arguments.encrypted_regex.as_deref(), Some("^password$"));
    let Ok(Parsed::Run(arguments)) = run(&["edit", "--unencrypted-regex=^host$", "s.yaml"]) else {
        panic!("not parsed");
    };
    assert_eq!(arguments.unencrypted_regex.as_deref(), Some("^host$"));
    assert!(
        run(&[
            "encrypt",
            "--encrypted-regex",
            "a",
            "--unencrypted-regex",
            "b",
            "s.yaml"
        ])
        .unwrap_err()
        .contains("cannot be used together")
    );
    for command in ["decrypt", "updatekeys", "recipients"] {
        assert!(
            run(&[command, "--encrypted-regex", "a", "s.yaml"])
                .unwrap_err()
                .contains("only apply to encrypt and edit"),
            "{command}"
        );
    }
}

/// Names of a section of the help (`Commands:` or `Options:`): commands, long option names.
fn help_names(title: &str) -> Vec<String> {
    HELP.split(title)
        .nth(1)
        .unwrap_or_default()
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .map(str::trim_start)
        // An option line starts with `-`; its long name is the first word starting with `--`.
        .filter_map(|line| {
            if line.starts_with('-') {
                line.split_whitespace()
                    .find(|word| word.starts_with("--"))
                    .map(str::to_owned)
            } else if !line.starts_with('(') && line.chars().next()?.is_ascii_lowercase() {
                line.split_whitespace().next().map(str::to_owned)
            } else {
                None
            }
        })
        .collect()
}

/// Commands and options are listed in alphabetical order in the help.
#[test]
fn help_is_sorted() {
    for title in ["Commands:", "Options:"] {
        let names = help_names(title);
        let mut sorted = names.clone();
        sorted.sort();
        assert!(names.len() > 4, "{title} {names:?}");
        assert_eq!(names, sorted, "{title}");
    }
}

/// The man page and the shell completions of the packages know every command and option.
#[test]
fn packaging_files_follow_the_help() {
    let read = |file: &str| {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("packaging")
                .join(file),
        )
        .unwrap()
    };
    let man = read("sops-mini.1");
    let bash = read("completions/sops-mini.bash");
    let zsh = read("completions/_sops-mini");
    let fish = read("completions/sops-mini.fish");
    for command in help_names("Commands:") {
        for (file, text) in [
            ("man", &man),
            ("bash", &bash),
            ("zsh", &zsh),
            ("fish", &fish),
        ] {
            assert!(text.contains(&command), "{file}: {command}");
        }
    }
    for option in help_names("Options:") {
        let long = option.trim_start_matches('-');
        assert!(man.contains(&option.replace('-', "\\-")), "man: {option}");
        assert!(bash.contains(&option), "bash: {option}");
        assert!(zsh.contains(&option), "zsh: {option}");
        assert!(fish.contains(&format!("-l {long} ")), "fish: {option}");
    }
}
