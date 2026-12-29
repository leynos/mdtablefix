//! Exercise footnote proof adapters through stdin and CLI option composition.
use assert_cmd::Command;
use rstest::rstest;

#[rstest]
#[case::fenced("```\nnote.7\n```\nnote.7\n", "```\nnote.7\n```\nnote.[^1]\n", false)]
#[case::definition_first(include_str!("../data/footnotes_definition_first_input.txt"),
    "[^2]: Earlier definition.\n\nLater reference[^1] and then[^2].\n", false)]
#[case::setext("note.7\n---\n\nText.7\n", "## note.7\n\nText.[^1]\n", true)]
fn footnote_pipeline_serializes_expected_bytes(
    #[case] input: &str,
    #[case] expected: &'static str,
    #[case] headings: bool,
) {
    let mut command = Command::cargo_bin("mdtablefix").expect("binary must exist");
    command.arg("--footnotes");
    if headings {
        command.arg("--headings");
    }
    command
        .write_stdin(input)
        .assert()
        .success()
        .stdout(expected);
}
