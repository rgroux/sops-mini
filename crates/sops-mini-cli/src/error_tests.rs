use std::io;
use std::path::Path;

use super::CliError;

#[test]
fn messages_name_the_file_or_forward_the_library_error() {
    let io = CliError::io(
        Path::new("secrets.yaml"),
        io::Error::new(io::ErrorKind::NotFound, "not found"),
    );
    assert_eq!(io.to_string(), "secrets.yaml: not found");
    assert_eq!(CliError::message("stop").to_string(), "stop");
    let library = CliError::from(sops_mini::Error::NotSops);
    assert_eq!(library.to_string(), sops_mini::Error::NotSops.to_string());
}
