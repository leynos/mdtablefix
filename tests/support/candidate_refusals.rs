//! The process-level cases for what the loader and the `extends` pre-scan read.
//!
//! The pre-scan in `src/config_extends.rs` exists to read the files the loader
//! is about to read, so that no parent named by `extends` is ever opened. "The
//! files the loader is about to read" is therefore a contract between two
//! pieces of code, and these are its process-level cases: the ones that need a
//! working directory, or a process that must terminate, to be visible at all.
//!
//! The two walks must agree about which file is in play. The loader follows a
//! symlink wherever it points, so the pre-scan refuses a target that leaves the
//! candidate's directory before the loader can read it; otherwise a committed
//! dotfile link could disclose a line of any readable file. A candidate that is
//! not a regular file is still refused without being opened, which is what
//! keeps a FIFO from blocking the run. A repository can commit either shape,
//! which is why they are pinned here rather than left to inspection.
//!
//! A module of its own for the same reason as `permission_denial`: each
//! integration-test binary compiles its own copy of a `#[path]` module, and
//! `-D warnings` makes every item this file never calls a `dead_code` error, so
//! a helper only this file needs must live in a file only this file declares.

use std::time::Duration;

use super::fixture::Fixture;

/// How long a run may take before the test calls it a hang.
///
/// The FIFO case waits forever if the guard is removed, and a test that hangs
/// is worse than one that fails: it stalls the suite instead of naming the
/// defect. This is a generous ceiling for a binary that formats one small
/// file, and it is only reached on the regression it exists to catch.
const HANG_CEILING: Duration = Duration::from_secs(20);

/// An escaping project symlink is refused before its target is read.
///
/// A `.mdtablefix.toml` symlink climbing out of the checkout is the shape a
/// repository could commit. The loader follows it and quotes a line from a
/// malformed target into its diagnostic, which the composition root prints, so
/// the pre-scan refuses the link itself. The target is deliberately malformed
/// and holds a marker; neither stream may carry it.
#[test]
fn an_escaping_project_symlink_is_refused_before_its_target_is_read() {
    let fixture = Fixture::new();
    let neighbouring = tempfile::tempdir().expect("create a directory beside the fixture tree");
    let outside = neighbouring.path().join("credentials");
    std::fs::write(&outside, "api_key = hunter2\n").expect("write the credential file");
    let project = fixture.root().join(".mdtablefix.toml");
    std::os::unix::fs::symlink(&outside, &project).expect("create the symlink");
    assert!(
        outside.is_file(),
        "the target must exist, or the refusal proves nothing"
    );

    let run = fixture.run(&["--check", "drift.md"], "");

    assert_eq!(
        run.status, 2,
        "stdout: {} stderr: {}",
        run.stdout, run.stderr
    );
    assert!(
        run.stdout.is_empty(),
        "standard output must stay empty: {}",
        run.stdout
    );
    assert!(
        run.stderr.contains("symbolic link"),
        "the pre-scan must refuse the link itself: {}",
        run.stderr
    );
    assert!(
        !run.stdout.contains("hunter2") && !run.stderr.contains("hunter2"),
        "the target's content must never reach either stream: stdout: {} stderr: {}",
        run.stdout,
        run.stderr
    );
}

/// A candidate that is not a regular file is refused, and does not block.
///
/// A FIFO is the case that hangs rather than fails when the candidate is
/// opened instead of statted: opening one for reading waits for a writer that
/// never comes. The loader stats first and reports the entry, so the run must
/// terminate with the ordinary file diagnostic.
#[test]
fn a_project_fifo_is_refused_without_blocking() {
    let fixture = Fixture::new();
    let project = fixture.root().join(".mdtablefix.toml");
    let status = std::process::Command::new("mkfifo")
        .arg(&project)
        .status()
        .expect("run mkfifo");
    assert!(status.success(), "mkfifo failed: {status}");

    // Bounded, because a run that blocks never returns to be asserted on.
    // `assert_cmd` kills the child at the deadline, so the status becomes the
    // signal's rather than a passing code.
    let run = Fixture::finish(
        fixture
            .command()
            .args(["--check", "drift.md"])
            .timeout(HANG_CEILING),
    );

    assert_eq!(
        run.status, 2,
        "the run must fail, not succeed or hang: stdout: {} stderr: {}",
        run.stdout, run.stderr
    );
    assert!(
        run.stderr.contains("not a regular file"),
        "the loader names the reason: {}",
        run.stderr
    );
}
