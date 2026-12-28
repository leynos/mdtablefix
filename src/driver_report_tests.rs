//! Unit tests for the assessment and the reporting modes' payloads.
//!
//! `assess` is the read half of every mode; `analyse` is what the reporting
//! modes do with it. Both are pinned here rather than through the binary, so a
//! payload can be asserted without the process boundary between.

use camino::Utf8Path;
use mdtablefix::report::LineDelta;
use rstest::rstest;
// Wrapper over `tracing_test::traced_test`; see `test_macros` for why.
use test_macros::traced_test;

use super::{
    ConflictGuard,
    Mode,
    analyse,
    assess,
    test_support::{ALIGNED, RAGGED, align, fixture, identity, read, readable},
};

/// `INV-PREDICTS`: a formatter that reproduces its input reports no change, so
/// a clean file is never reported as drift.
#[test]
fn assess_reports_no_change_for_its_own_output() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("clean.md", ALIGNED)?;

    let assessment = assess(&readable(&directory)?, Utf8Path::new("clean.md"), &identity)
        .expect("assess fixture");

    anyhow::ensure!(
        !assessment.is_changed(),
        "a fixed point must report no change"
    );
    Ok(())
}

/// `INV-PREDICTS`: a formatter that rewrites the text reports a change, which
/// is what makes the no-change case above meaningful.
#[test]
fn assess_reports_a_change_when_the_formatter_rewrites() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("ragged.md", RAGGED)?;

    let assessment =
        assess(&readable(&directory)?, Utf8Path::new("ragged.md"), &align).expect("assess fixture");

    anyhow::ensure!(
        assessment.is_changed(),
        "alignment must change a ragged table"
    );
    Ok(())
}

/// `INV-BOM`: a marked file that needs no Markdown change is not reported as
/// drift, because the mark survives both parsing and rendering.
#[test]
fn assess_keeps_a_byte_order_mark() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("bom.md", &format!("\u{FEFF}{ALIGNED}"))?;

    let assessment =
        assess(&readable(&directory)?, Utf8Path::new("bom.md"), &identity).expect("assess fixture");

    anyhow::ensure!(
        !assessment.is_changed(),
        "the byte-order mark must survive the round trip"
    );
    Ok(())
}

/// Unreadable paths are errors rather than unchanged files.
#[rstest]
#[case::missing_file("missing.md", "reading a missing file must fail")]
#[case::outside_capability("../escape.md", "a path outside the capability must fail")]
fn assess_rejects_an_unreadable_path(
    #[case] path: &str,
    #[case] reason: &str,
) -> anyhow::Result<()> {
    let (_dir, directory) = fixture("clean.md", ALIGNED)?;

    let result = assess(&readable(&directory)?, Utf8Path::new(path), &identity);

    anyhow::ensure!(result.is_err(), "{reason}");
    Ok(())
}

/// `INV-NOWRITE`: a reporting mode reports drift and leaves the file alone.
#[test]
fn check_reports_drift_without_writing() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("ragged.md", RAGGED)?;

    let (report, payload) = analyse(
        Mode::Check,
        &ConflictGuard::unguarded(),
        &directory,
        Utf8Path::new("ragged.md"),
        Utf8Path::new("ragged.md"),
        &align,
    )
    .expect("analyse fixture");

    anyhow::ensure!(report.is_changed, "a ragged table must report drift");
    anyhow::ensure!(
        report.display_path == Utf8Path::new("ragged.md"),
        "unexpected report path: {}",
        report.display_path
    );
    anyhow::ensure!(
        report.delta == LineDelta::between(RAGGED, ALIGNED),
        "incorrect alignment delta: {:?}",
        report.delta
    );
    anyhow::ensure!(
        payload == "ragged.md +3 -3\n",
        "unexpected check report: {payload:?}"
    );
    anyhow::ensure!(
        read(&directory, "ragged.md")? == RAGGED,
        "a reporting mode must not write"
    );
    Ok(())
}

/// A clean file produces no report line: the summary counts it as unchanged,
/// and standard output stays a list of drifting files only.
#[test]
fn check_reports_a_clean_file_with_no_payload() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("clean.md", ALIGNED)?;

    let (report, payload) = analyse(
        Mode::Check,
        &ConflictGuard::unguarded(),
        &directory,
        Utf8Path::new("clean.md"),
        Utf8Path::new("clean.md"),
        &identity,
    )
    .expect("analyse fixture");

    anyhow::ensure!(!report.is_changed, "a clean file must report no drift");
    anyhow::ensure!(
        report.delta == LineDelta::default(),
        "unexpected delta for clean input: {:?}",
        report.delta
    );
    anyhow::ensure!(payload.is_empty(), "expected no payload, got {payload:?}");
    Ok(())
}

/// The line-ending report names the path the user wrote, not the bare name the
/// capability reads by.
///
/// Two files called `a.md` in different directories would otherwise carry the
/// same `path` field, and a subscriber could not tell them apart. The two names
/// differ only for a nested file, which is what makes this discriminating: had
/// they been equal, the assertion would hold whichever one the report used.
#[test]
#[traced_test]
fn check_reports_the_path_the_user_wrote() -> anyhow::Result<()> {
    // The capability is the file's parent, as `open_file_parent` makes it: the
    // name the capability reads by is the bare `inner.md`, and the name the
    // user wrote is the one with the directory in front of it.
    let (_dir, directory) = fixture("nested/inner.md", RAGGED)?;
    let nested = directory
        .open_dir(Utf8Path::new("nested"))
        .expect("open the nested directory");

    let (_report, _payload) = analyse(
        Mode::Check,
        &ConflictGuard::unguarded(),
        &nested,
        Utf8Path::new("nested/inner.md"),
        Utf8Path::new("inner.md"),
        &align,
    )
    .expect("analyse fixture");

    anyhow::ensure!(
        logs_contain("nested/inner.md"),
        "the line-ending report must name the path the user wrote"
    );
    Ok(())
}

/// Prefixes every line of `text` with `marker`, which is how a unified diff
/// body presents its two sides.
fn marked(marker: char, text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        out.push(marker);
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `INV-EXIT` under the verbose rendering: the payload is a unified diff that
/// names the file on both sides, and the file is still not written.
#[test]
fn diff_reports_a_unified_diff_without_writing() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("ragged.md", RAGGED)?;

    let (report, payload) = analyse(
        Mode::Diff,
        &ConflictGuard::unguarded(),
        &directory,
        Utf8Path::new("ragged.md"),
        Utf8Path::new("ragged.md"),
        &align,
    )
    .expect("analyse fixture");

    anyhow::ensure!(report.is_changed, "a ragged table must report drift");
    anyhow::ensure!(
        report.delta == LineDelta::between(RAGGED, ALIGNED),
        "incorrect alignment delta: {:?}",
        report.delta
    );
    let expected = format!(
        "--- ragged.md\n+++ ragged.md\n@@ -1,3 +1,3 @@\n{}{}",
        marked('-', RAGGED),
        marked('+', ALIGNED),
    );
    anyhow::ensure!(
        payload == expected,
        "expected diff {expected:?}, got {payload:?}"
    );
    anyhow::ensure!(
        read(&directory, "ragged.md")? == RAGGED,
        "a reporting mode must not write"
    );
    Ok(())
}

/// A clean file produces no diff at all — not a header with no hunks, and not
/// an empty hunk. The unchanged arm is what this pins, and it is separate from
/// the `--check` case because the two renderings share that arm.
#[test]
fn diff_reports_a_clean_file_with_no_payload() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("clean.md", ALIGNED)?;

    let (report, payload) = analyse(
        Mode::Diff,
        &ConflictGuard::unguarded(),
        &directory,
        Utf8Path::new("clean.md"),
        Utf8Path::new("clean.md"),
        &identity,
    )
    .expect("analyse fixture");

    anyhow::ensure!(!report.is_changed, "a clean file must report no drift");
    anyhow::ensure!(payload.is_empty(), "expected no payload, got {payload:?}");
    Ok(())
}

/// The bare mode prints the formatted text and leaves the file alone: printing
/// is a read, however the payload is later rendered.
#[test]
fn print_reports_the_formatted_text_without_writing() -> anyhow::Result<()> {
    let (_dir, directory) = fixture("ragged.md", RAGGED)?;

    let (_report, payload) = analyse(
        Mode::Print,
        &ConflictGuard::unguarded(),
        &directory,
        Utf8Path::new("ragged.md"),
        Utf8Path::new("ragged.md"),
        &align,
    )
    .expect("analyse fixture");

    anyhow::ensure!(payload == ALIGNED, "unexpected printed table: {payload:?}");
    anyhow::ensure!(
        read(&directory, "ragged.md")? == RAGGED,
        "printing must leave the input untouched"
    );
    Ok(())
}

/// `REQ-GIT-010`: a listing is a list of paths, one per line, and it stays one
/// per line for a name Git's index may hold but a line cannot.
///
/// The NUL framing that lists the candidates is what admits a name holding a
/// line terminator, so the mode that prints names has to be the place that
/// keeps the two apart: the last four cases would each be two lines, or a
/// truncated one, if the path were printed as it stands.
#[rstest]
#[case("docs/guide.md", "docs/guide.md\n")]
#[case("docs/a b.md", "docs/a b.md\n")]
// Rust spellings: the name holds one backslash, the printed line two.
#[case("odd\\name.md", "odd\\\\name.md\n")]
#[case("two\nlines.md", "two\\nlines.md\n")]
#[case("carriage\rreturn.md", "carriage\\rreturn.md\n")]
fn list_files_prints_one_line_per_selected_path(
    #[case] name: &str,
    #[case] expected: &str,
) -> anyhow::Result<()> {
    let (_dir, directory) = fixture("clean.md", ALIGNED)?;
    let display_path = Utf8Path::new(name);

    let (report, payload) = analyse(
        Mode::ListFiles,
        &ConflictGuard::unguarded(),
        &directory,
        display_path,
        display_path,
        &identity,
    )
    .expect("list a path");

    anyhow::ensure!(
        payload == expected,
        "expected listing {expected:?}, got {payload:?}"
    );
    // The report names the path as the user wrote it, escaping and all: the
    // escaping belongs to the line a reader parses, not to the name itself.
    anyhow::ensure!(
        report.display_path == display_path,
        "listing changed {display_path:?} to {:?}",
        report.display_path
    );
    anyhow::ensure!(!report.is_changed, "a listing assesses no content");
    Ok(())
}
