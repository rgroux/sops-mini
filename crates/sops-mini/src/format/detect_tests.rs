use std::path::Path;

use super::{Format, detect_format};
use crate::Error;

#[test]
fn yaml_toml_and_json_extensions_are_detected() {
    assert_eq!(detect_format(Path::new("secrets.yaml")), Ok(Format::Yaml));
    assert_eq!(
        detect_format(Path::new("dir/secrets.YML")),
        Ok(Format::Yaml)
    );
    assert_eq!(
        detect_format(Path::new("secrets.enc.toml")),
        Ok(Format::Toml)
    );
    assert_eq!(detect_format(Path::new("app.JSON")), Ok(Format::Json));
}

#[test]
fn other_names_are_binary_files_like_in_sops() {
    for file in [
        "Makefile",
        "server.key",
        "secrets.yaml.enc",
        "a.bin",
        "dir.d/noext",
    ] {
        assert_eq!(detect_format(Path::new(file)), Ok(Format::Binary), "{file}");
    }
}

#[test]
fn dotenv_and_ini_are_unsupported() {
    for (file, what) in [
        (".env", "dotenv format"),
        ("a.env", "dotenv format"),
        ("a.ini", "INI format"),
    ] {
        assert_eq!(
            detect_format(Path::new(file)),
            Err(Error::Unsupported {
                what: what.to_owned()
            }),
            "{file}"
        );
    }
    assert_eq!(
        "xml".parse::<Format>(),
        Err(Error::Unsupported {
            what: "format `xml`".to_owned()
        })
    );
}

#[test]
fn names_round_trip() {
    for format in [Format::Yaml, Format::Toml, Format::Json, Format::Binary] {
        assert_eq!(format.name().parse::<Format>(), Ok(format));
    }
    assert_eq!("YAML".parse::<Format>(), Ok(Format::Yaml));
}

#[test]
fn formats_are_shown_by_name() {
    assert_eq!(Format::Yaml.to_string(), "YAML");
    assert_eq!(Format::Binary.to_string(), "binary");
}
