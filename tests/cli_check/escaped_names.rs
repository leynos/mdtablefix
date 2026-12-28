//! Escaped paths stay inside one terminal-facing report record.

#[cfg(unix)]
use super::{RAGGED, stdout_of, test_fs::TestDir};
use super::{run_in, status_of, stderr_of};

/// A valid path spelling with line, terminal and literal escape characters.
#[cfg(unix)]
fn unusual_name() -> String { "line\nbreak\t\u{1b}\u{2028}\\n.md".to_owned() }

/// The corresponding reversible spelling used in reports and diagnostics.
#[cfg(unix)]
fn escaped_name() -> &'static str { "line\\nbreak\\t\\u{1b}\\u{2028}\\\\n.md" }

#[test]
#[cfg(unix)]
fn check_report_keeps_an_unusual_filename_on_one_line() {
    let directory = TestDir::new().expect("create temporary directory");
    let name = unusual_name();
    directory
        .directory()
        .write(&name, RAGGED)
        .expect("write ragged fixture");

    let output = run_in(directory.path().as_std_path(), &["--check", &name]);

    assert_eq!(
        status_of(&output),
        1,
        "drift must keep the documented check status"
    );
    assert_eq!(
        stdout_of(&output),
        format!("{} +3 -3\n", escaped_name()),
        "check output must encode the filename within one report line"
    );
}

#[test]
#[cfg(unix)]
fn diff_headers_keep_an_unusual_filename_on_one_line() {
    let directory = TestDir::new().expect("create temporary directory");
    let name = unusual_name();
    directory
        .directory()
        .write(&name, RAGGED)
        .expect("write ragged fixture");

    let output = run_in(directory.path().as_std_path(), &["--diff", &name]);
    let stdout = stdout_of(&output);

    assert_eq!(
        status_of(&output),
        1,
        "drift must keep the documented diff status"
    );
    assert!(
        stdout.starts_with(&format!("--- {0}\n+++ {0}\n", escaped_name())),
        "both diff headers must contain the same one-line filename encoding: {stdout:?}"
    );
    assert_eq!(
        stdout
            .lines()
            .filter(|line| line.starts_with("--- "))
            .count(),
        1,
        "the filename must not forge a second deleted-file header"
    );
}

#[test]
fn missing_path_diagnostic_uses_the_same_filename_encoding() {
    let directory = tempfile::tempdir().expect("create temporary directory");
    let missing = "missing\nname.md";

    let output = run_in(directory.path(), &["--check", missing]);
    let stderr = stderr_of(&output);

    assert_eq!(
        status_of(&output),
        2,
        "an unreadable path must exit with an error"
    );
    assert_eq!(
        stderr.lines().next(),
        Some("reading missing\\nname.md"),
        "the diagnostic must name the path using its reversible one-line spelling: {stderr:?}"
    );
    assert!(
        !stderr.contains(missing),
        "the diagnostic must not contain the raw line separator: {stderr:?}"
    );
}
