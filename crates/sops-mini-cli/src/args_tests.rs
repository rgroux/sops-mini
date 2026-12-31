use std::ffi::OsString;

use super::{CommandName, Parsed, parse};
use crate::help;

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
    assert_eq!(run(&["--help"]), Ok(Parsed::Help(None)));
    assert_eq!(run(&[]), Ok(Parsed::Help(None)));
    assert_eq!(run(&["help"]), Ok(Parsed::Help(None)));
    assert_eq!(run(&["decrypt", "-V"]), Ok(Parsed::Version));
    let updatekeys = Ok(Parsed::Help(Some(CommandName::UpdateKeys)));
    assert_eq!(run(&["updatekeys", "--help"]), updatekeys);
    assert_eq!(run(&["-h", "updatekeys"]), updatekeys);
    assert_eq!(
        run(&["updatekeys", "--rm-age", "x", "-h", "a", "b"]),
        updatekeys
    );
    assert_eq!(run(&["help", "updatekeys"]), updatekeys);
    assert!(
        run(&["help", "rotate"])
            .unwrap_err()
            .contains("unknown command")
    );
    // After `--`, `-h` is a file name.
    assert!(matches!(run(&["decrypt", "--", "-h"]), Ok(Parsed::Run(_))));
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
    assert_eq!(
        run(&["decrypt", "--rm-age", "x", "f"]).unwrap_err(),
        "--rm-age does not apply to decrypt (see `sops-mini decrypt --help`)"
    );
    for (arguments, option) in [
        (&["decrypt", "--age", "x", "f"][..], "--age does not apply"),
        (&["edit", "-i", "f"], "--in-place does not apply to edit"),
        (&["encrypt", "-y", "f"], "--yes does not apply"),
        (&["--yes", "encrypt", "f"], "--yes does not apply"),
        (
            &["recipients", "--config", "c", "f"],
            "--config does not apply",
        ),
    ] {
        assert!(
            run(arguments).unwrap_err().contains(option),
            "{arguments:?}"
        );
    }
    assert!(
        run(&["decrypt", "--bogus", "f"])
            .unwrap_err()
            .contains("(see `sops-mini decrypt --help`)")
    );
    assert!(run(&["decrypt", "a", "b"]).is_err());
}

/// `keygen` is the only command whose file may be left out.
#[test]
fn keygen_file_is_optional() {
    for (arguments, file, classic, save) in [
        (&["keygen"][..], "", false, false),
        (&["keygen", "--save"], "", false, true),
        (&["keygen", "--classic", "k.txt"], "k.txt", true, false),
    ] {
        let Ok(Parsed::Run(arguments)) = run(arguments) else {
            panic!("not parsed");
        };
        assert_eq!(arguments.command, CommandName::Keygen);
        assert_eq!(arguments.file.to_str(), Some(file));
        assert_eq!(arguments.classic, classic);
        assert_eq!(arguments.save, save);
    }
    assert!(run(&["keygen", "a", "b"]).is_err());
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
                .contains("--encrypted-regex does not apply"),
            "{command}"
        );
    }
}

/// Names of a section of a help (`Commands:` or `Options:`): commands, long option names.
fn help_names(text: &str, title: &str) -> Vec<String> {
    text.split(&format!("\n{title}"))
        .nth(1)
        .unwrap_or_default()
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .map(str::trim_start)
        // An option line starts with `-`; its long name is the first word starting with `--`. Other
        // lines of an options section continue a description.
        .filter_map(|line| {
            if line.starts_with('-') {
                line.split_whitespace()
                    .find(|word| word.starts_with("--"))
                    .map(str::to_owned)
            } else if !title.starts_with("Options")
                && !line.starts_with('(')
                && line.chars().next()?.is_ascii_lowercase()
            {
                line.split_whitespace().next().map(str::to_owned)
            } else {
                None
            }
        })
        .collect()
}

const COMMANDS: [CommandName; 8] = [
    CommandName::Decrypt,
    CommandName::Edit,
    CommandName::Encrypt,
    CommandName::Keygen,
    CommandName::Recipients,
    CommandName::Set,
    CommandName::Unset,
    CommandName::UpdateKeys,
];

/// Every option of every help: the general one, then those of the commands.
fn all_options() -> Vec<String> {
    let mut options = help_names(help::GENERAL, "Options");
    for command in COMMANDS {
        options.extend(help_names(help::of(command), "Options:"));
    }
    options.sort();
    options.dedup();
    options
}

/// The general help lists every option of every command, once.
#[test]
fn general_help_lists_every_option() {
    let mut expected = vec!["--help".to_owned(), "--version".to_owned()];
    for command in COMMANDS {
        expected.extend(command.options().iter().map(|option| format!("--{option}")));
    }
    expected.sort();
    expected.dedup();
    assert_eq!(help_names(help::GENERAL, "Options"), expected);
}

/// Commands and options are listed in alphabetical order in every help.
#[test]
fn helps_are_sorted() {
    let mut sections = vec![
        help_names(help::GENERAL, "Commands:"),
        help_names(help::GENERAL, "Options"),
    ];
    sections.extend(COMMANDS.map(|command| help_names(help::of(command), "Options:")));
    for names in sections {
        let mut sorted = names.clone();
        sorted.sort();
        assert!(names.len() >= 3, "{names:?}");
        assert_eq!(names, sorted);
    }
    assert_eq!(
        help_names(help::GENERAL, "Commands:"),
        COMMANDS.map(CommandName::name)
    );
}

/// The help of a command lists exactly the options that the command accepts.
#[test]
fn command_helps_follow_the_parser() {
    for command in COMMANDS {
        let name = command.name();
        let text = help::of(command);
        assert!(text.starts_with(&format!("sops-mini {name}: ")), "{name}");
        assert!(
            text.contains(&format!("Usage: sops-mini {name} ")),
            "{name}"
        );
        let mut listed: Vec<String> = help_names(text, "Options:")
            .into_iter()
            .filter(|option| !matches!(option.as_str(), "--help" | "--version"))
            .collect();
        listed.sort();
        let accepted: Vec<String> = command
            .options()
            .iter()
            .map(|option| format!("--{option}"))
            .collect();
        assert_eq!(listed, accepted, "{name}");
        // Each accepted option parses, each other one is refused.
        for option in all_options() {
            let value = if matches!(
                option.as_str(),
                "--allow-mixed-pq"
                    | "--classic"
                    | "--in-place"
                    | "--json"
                    | "--quiet"
                    | "--save"
                    | "--value-stdin"
                    | "--yes"
                    | "--help"
                    | "--version"
            ) {
                None
            } else {
                Some("x")
            };
            if matches!(option.as_str(), "--help" | "--version") {
                continue;
            }
            let mut arguments = vec![name, option.as_str()];
            arguments.extend(value);
            arguments.push("f");
            let result = run(&arguments);
            if accepted.contains(&option) {
                assert!(
                    !matches!(&result, Err(error) if error.contains("does not apply")),
                    "{arguments:?}"
                );
            } else {
                assert!(
                    result.unwrap_err().contains("does not apply"),
                    "{arguments:?}"
                );
            }
        }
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
    for command in COMMANDS.map(CommandName::name) {
        for (file, text) in [
            ("man", &man),
            ("bash", &bash),
            ("zsh", &zsh),
            ("fish", &fish),
        ] {
            assert!(text.contains(command), "{file}: {command}");
        }
    }
    for option in all_options() {
        let long = option.trim_start_matches('-');
        assert!(man.contains(&option.replace('-', "\\-")), "man: {option}");
        assert!(bash.contains(&option), "bash: {option}");
        assert!(zsh.contains(&option), "zsh: {option}");
        assert!(fish.contains(&format!("-l {long} ")), "fish: {option}");
    }
}
