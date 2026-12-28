//! Byte-exact tests for majority line-ending preservation.
//!
//! The command-line interface must terminate every output line with the style
//! holding the strict majority of the input's line endings, so a CRLF document
//! is never rewritten as LF. Assertions compare raw bytes, because `String`
//! helpers such as `lines` would hide the difference between `\r\n` and `\n`.

use std::fs;

use rstest::rstest;
use tempfile::tempdir;

#[path = "support/cli_args.rs"]
mod cli_args;
#[path = "support/cli_stdin.rs"]
mod cli_stdin;

use cli_args::run_cli_with_args;
use cli_stdin::run_cli_with_stdin;

/// A named input document and the exact bytes the formatter must emit.
struct LineEndingCase {
    name: &'static str,
    input: &'static str,
    expected: &'static str,
}

/// Consistent styles, both majority styles in a mixed document, the LF
/// tie-break, and a document with no line ending at all.
const CASES: &[LineEndingCase] = &[
    LineEndingCase {
        name: "line_feeds_only",
        input: "| A | B |\n| --- | --- |\n| 1 | 2 |\n",
        expected: "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n",
    },
    LineEndingCase {
        name: "carriage_returns_only",
        input: "| A | B |\r\n| --- | --- |\r\n| 1 | 2 |\r\n",
        expected: "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n",
    },
    LineEndingCase {
        name: "carriage_return_majority",
        input: "| A | B |\r\n| --- | --- |\r\n| 1 | 2 |\n",
        expected: "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n",
    },
    LineEndingCase {
        name: "line_feed_majority",
        input: "| A | B |\n| --- | --- |\n| 1 | 2 |\r\n",
        expected: "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n",
    },
    // One ending of each style: neither holds a majority, and the documented
    // tie-break selects LF regardless of which style appears first.
    LineEndingCase {
        name: "no_majority_defaults_to_line_feeds",
        input: "| A | B |\n| --- | --- |\r\n",
        expected: "| A   | B   |\n| --- | --- |\n",
    },
    LineEndingCase {
        name: "no_line_endings",
        input: "Only prose",
        expected: "Only prose\n",
    },
];

/// Compare raw output bytes so that CRLF and LF remain distinguishable.
#[track_caller]
fn assert_output(name: &str, expected: &str, actual: &[u8]) {
    assert_eq!(
        actual,
        expected.as_bytes(),
        "case `{name}` produced the wrong bytes"
    );
}

#[rstest]
fn stdout_preserves_the_majority_line_ending() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir().expect("failed to create temporary directory");
    for case in CASES {
        let fixture = dir.path().join(format!("{}.md", case.name));
        fs::write(&fixture, case.input).expect("failed to write fixture");
        let path = fixture.to_str().expect("fixture path is not valid UTF-8");
        let output = run_cli_with_args(&[path])?
            .success()
            .get_output()
            .stdout
            .clone();
        assert_output(case.name, case.expected, &output);
    }
    Ok(())
}

#[rstest]
fn in_place_preserves_the_majority_line_ending() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir().expect("failed to create temporary directory");
    for case in CASES {
        let fixture = dir.path().join(format!("in-place-{}.md", case.name));
        fs::write(&fixture, case.input).expect("failed to write fixture");
        let path = fixture.to_str().expect("fixture path is not valid UTF-8");
        run_cli_with_args(&["--in-place", path])?.success();
        let actual = fs::read(path).expect("failed to read rewritten fixture");
        assert_output(case.name, case.expected, &actual);
    }
    Ok(())
}

#[rstest]
fn stdin_preserves_the_majority_line_ending() -> Result<(), Box<dyn std::error::Error>> {
    for case in CASES {
        let output = run_cli_with_stdin(&[], case.input)?
            .success()
            .get_output()
            .stdout
            .clone();
        assert_output(case.name, case.expected, &output);
    }
    Ok(())
}

#[rstest]
fn wrapped_prose_keeps_its_carriage_return_endings() -> Result<(), Box<dyn std::error::Error>> {
    const INPUT: &str = concat!(
        "The formatter must preserve the majority line-ending style of the input ",
        "document so that a file authored on Windows is not rewritten with Unix ",
        "line feeds.\r\n",
    );
    const EXPECTED: &str = concat!(
        "The formatter must preserve the majority line-ending style of the input\r\n",
        "document so that a file authored on Windows is not rewritten with Unix line\r\n",
        "feeds.\r\n",
    );

    let dir = tempdir().expect("failed to create temporary directory");
    let fixture = dir.path().join("wrapped.md");
    fs::write(&fixture, INPUT).expect("failed to write fixture");
    let path = fixture.to_str().expect("fixture path is not valid UTF-8");

    let output = run_cli_with_args(&["--wrap", path])?
        .success()
        .get_output()
        .stdout
        .clone();
    assert_output("wrapped_prose_stdout", EXPECTED, &output);

    run_cli_with_args(&["--wrap", "--in-place", path])?.success();
    let actual = fs::read(path).expect("failed to read rewritten fixture");
    assert_output("wrapped_prose_in_place", EXPECTED, &actual);
    Ok(())
}

#[rstest]
fn fenced_code_block_endings_decide_the_majority() -> Result<(), Box<dyn std::error::Error>> {
    // Detection is per document, so endings inside a fence count too: the five
    // CRLF endings (four code lines and the closing fence) outnumber the four
    // LF endings outside the fence. The surrounding LF lines are therefore
    // re-terminated as CRLF along with the code sample.
    const INPUT: &str = "Before.\n\n```\na\r\nb\r\nc\r\nd\r\n```\r\nAfter.\n";
    const EXPECTED: &str = "Before.\r\n\r\n```\r\na\r\nb\r\nc\r\nd\r\n```\r\nAfter.\r\n";

    let dir = tempdir().expect("failed to create temporary directory");
    let fixture = dir.path().join("fenced.md");
    fs::write(&fixture, INPUT).expect("failed to write fixture");
    let path = fixture.to_str().expect("fixture path is not valid UTF-8");

    let output = run_cli_with_args(&[path])?
        .success()
        .get_output()
        .stdout
        .clone();
    assert_output("fenced_code_block_stdout", EXPECTED, &output);

    run_cli_with_args(&["--in-place", path])?.success();
    let actual = fs::read(path).expect("failed to read rewritten fixture");
    assert_output("fenced_code_block_in_place", EXPECTED, &actual);
    Ok(())
}

#[rstest]
fn multiple_files_each_keep_their_own_line_endings() -> Result<(), Box<dyn std::error::Error>> {
    const LF_INPUT: &str = "|A|B|\n|---|---|\n|1|2|\n";
    const LF_EXPECTED: &str = "| A   | B   |\n| --- | --- |\n| 1   | 2   |\n";
    const CRLF_INPUT: &str = "|A|B|\r\n|---|---|\r\n|1|2|\r\n";
    const CRLF_EXPECTED: &str = "| A   | B   |\r\n| --- | --- |\r\n| 1   | 2   |\r\n";

    let dir = tempdir().expect("failed to create temporary directory");
    let lf_path = dir.path().join("lf.md");
    let crlf_path = dir.path().join("crlf.md");
    fs::write(&lf_path, LF_INPUT).expect("failed to write fixture");
    fs::write(&crlf_path, CRLF_INPUT).expect("failed to write fixture");
    let lf = lf_path.to_str().expect("fixture path is not valid UTF-8");
    let crlf = crlf_path.to_str().expect("fixture path is not valid UTF-8");

    // Standard output concatenates each file's formatted text in argument
    // order, so a style detected once per invocation rather than once per file
    // would show up as one file adopting the other's endings.
    let output = run_cli_with_args(&[crlf, lf])?
        .success()
        .get_output()
        .stdout
        .clone();
    assert_output(
        "multi-file standard output",
        &format!("{CRLF_EXPECTED}{LF_EXPECTED}"),
        &output,
    );

    run_cli_with_args(&["--in-place", lf, crlf])?.success();
    assert_output("in-place LF file", LF_EXPECTED, &fs::read(&lf_path)?);
    assert_output("in-place CRLF file", CRLF_EXPECTED, &fs::read(&crlf_path)?);
    Ok(())
}

#[rstest]
fn empty_file_produces_empty_output() -> Result<(), Box<dyn std::error::Error>> {
    let dir = tempdir().expect("failed to create temporary directory");
    let fixture = dir.path().join("empty.md");
    fs::write(&fixture, "").expect("failed to write fixture");
    let path = fixture.to_str().expect("fixture path is not valid UTF-8");

    let output = run_cli_with_args(&[path])?
        .success()
        .get_output()
        .stdout
        .clone();
    assert_output("empty file stdout", "", &output);

    run_cli_with_args(&["--in-place", path])?.success();
    assert_output("empty file in place", "", &fs::read(path)?);
    Ok(())
}

#[rstest]
fn empty_stdin_prints_one_line_feed() -> Result<(), Box<dyn std::error::Error>> {
    // Historical stdin contract: one terminator even when no lines are
    // produced, and LF because the input carries no line ending to detect.
    let output = run_cli_with_stdin(&[], "")?
        .success()
        .get_output()
        .stdout
        .clone();
    assert_output("empty stdin", "\n", &output);
    Ok(())
}
