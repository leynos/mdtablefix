//! CLI regression tests for wrap behaviour around verbatim code blocks.

use anyhow::{Result, ensure};
use assert_cmd::Command;
use rstest::rstest;

#[path = "common/fs.rs"]
mod test_fs;
use test_fs::TestDir;

fn run_wrap_in_place_and_read_back(input: &str) -> Result<String> {
    let dir = TestDir::new()?;
    dir.directory().write("input.md", input)?;
    let file_path = dir.path().join("input.md");

    let mut command = Command::cargo_bin("mdtablefix")?;
    command
        .args(["--wrap", "--in-place"])
        .arg(file_path.as_std_path())
        .assert()
        .success()
        .stdout("")
        .stderr("");

    Ok(dir.directory().read_to_string("input.md")?)
}

/// Guards issue #261 by asserting `--wrap --in-place` leaves shell code blocks
/// byte-identical for both fenced and indented forms.
#[rstest]
#[case(
    concat!(
        "## Verification\n",
        "\n",
        "```bash\n",
        "set -o pipefail\n",
        "make check-fmt 2>&1 | tee /tmp/fmt.log\n",
        "make lint 2>&1 | tee /tmp/lint.log\n",
        "make test 2>&1 | tee /tmp/test.log\n",
        "```\n",
    ),
    "fenced code blocks must remain byte-identical",
)]
#[case(
    concat!(
        "## Verification\n",
        "\n",
        "    set -o pipefail\n",
        "    make check-fmt 2>&1 | tee /tmp/fmt.log\n",
        "    make lint 2>&1 | tee /tmp/lint.log\n",
        "    make test 2>&1 | tee /tmp/test.log\n",
    ),
    "indented code blocks must remain byte-identical",
)]
fn cli_wrap_in_place_preserves_shell_block_verbatim(
    #[case] input: &str,
    #[case] message: &str,
) -> Result<()> {
    let actual = run_wrap_in_place_and_read_back(input)?;
    ensure!(
        actual == input,
        "{message}: expected {input:?}, got {actual:?}"
    );
    Ok(())
}

/// Guards issue #261 by asserting `--wrap --in-place` keeps fenced code blocks
/// intact even when there is no blank line after the heading, content follows
/// the block, and the source file lacks a trailing newline.
#[test]
fn cli_wrap_in_place_preserves_fenced_block_without_final_newline() -> Result<()> {
    let input = concat!(
        "## Verification\n",
        "```bash\n",
        "set -o pipefail\n",
        "make check-fmt 2>&1 | tee /tmp/fmt.log\n",
        "make lint 2>&1 | tee /tmp/lint.log\n",
        "make test 2>&1 | tee /tmp/test.log\n",
        "```\n",
        "Trailing paragraph without final newline",
    );
    let expected = concat!(
        "## Verification\n",
        "```bash\n",
        "set -o pipefail\n",
        "make check-fmt 2>&1 | tee /tmp/fmt.log\n",
        "make lint 2>&1 | tee /tmp/lint.log\n",
        "make test 2>&1 | tee /tmp/test.log\n",
        "```\n",
        "Trailing paragraph without final newline\n",
    );

    let actual = run_wrap_in_place_and_read_back(input)?;
    ensure!(actual == expected, "expected {expected:?}, got {actual:?}");
    Ok(())
}

#[test]
fn cli_wrap_in_place_preserves_inline_footnote_references() -> Result<()> {
    let input = concat!(
        "This sentence has enough preceding text to make the formatter choose ",
        "a bad wrap point near this reference ",
        "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx.",
        "[^4] This sentence follows the reference marker.\n",
        "\n",
        "[^4]: Footnote body.\n",
    );

    let actual = run_wrap_in_place_and_read_back(input)?;

    ensure!(
        actual.matches("[^4]").count() == 2,
        "expected exactly two footnote markers in {actual:?}"
    );
    ensure!(
        actual.contains("[^4]: Footnote body."),
        "expected output to contain {:?}, got {actual:?}",
        "[^4]: Footnote body."
    );
    ensure!(
        !actual.contains("[\n"),
        "expected output to exclude {:?}, got {actual:?}",
        "[\n"
    );
    ensure!(
        !actual.contains("\n^4]"),
        "expected output to exclude {:?}, got {actual:?}",
        "\n^4]"
    );
    Ok(())
}

#[test]
fn cli_wrap_in_place_reattaches_split_inline_footnote_reference() -> Result<()> {
    let input = concat!(
        "This paragraph was previously wrapped so that its sentence citation.\n",
        "  [^353] drifted away from the punctuation that it annotates, while ",
        "the rest of the paragraph remains ordinary prose.\n",
        "\n",
        "[^353]: Footnote body.\n",
    );

    let actual = run_wrap_in_place_and_read_back(input)?;

    ensure!(
        actual.contains("citation.[^353]"),
        "expected output to contain {:?}, got {actual:?}",
        "citation.[^353]"
    );
    ensure!(
        actual.contains("[^353]: Footnote body."),
        "expected output to contain {:?}, got {actual:?}",
        "[^353]: Footnote body."
    );
    ensure!(
        !actual.contains(".\n[^353]"),
        "expected output to exclude {:?}, got {actual:?}",
        ".\n[^353]"
    );
    ensure!(
        !actual.contains(".\n [^353]"),
        "expected output to exclude {:?}, got {actual:?}",
        ".\n [^353]"
    );
    Ok(())
}
