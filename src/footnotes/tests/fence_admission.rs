//! Check when inline conversion protects code and resumes rewriting prose.
//!
//! These cases exercise the public conversion path across fence boundaries
//! and guard against treating indented code or inline spans as open fences.

use rstest::rstest;

use super::convert_inline_footnotes;

#[rstest]
#[case::close(["```rust", "note.7", "```"])]
#[case::quote_exit(["> ~~~", "> note.7", "> note.8"])]
fn inline_conversion_resumes_after_fenced_text(#[case] literal: [&str; 3]) {
    let mut source = literal.map(String::from).to_vec();
    source.push("note.7".to_owned());
    let mut expected = literal.map(String::from).to_vec();
    expected.push("note.[^7]".to_owned());
    assert_eq!(
        convert_inline_footnotes(&source),
        expected,
        "only prose after the fence should be converted"
    );
}

/// Indented code cannot swallow later prose by opening a persistent fence.
#[rstest]
#[case("    ```")]
#[case("\t~~~")]
#[case(">     ```")]
fn indented_marker_does_not_open_a_fence(#[case] marker: &str) {
    let input = [marker, "", "note.7"].map(String::from);
    let expected = [marker, "", "note.[^7]"].map(String::from);
    assert_eq!(
        convert_inline_footnotes(&input),
        expected,
        "an indented-code marker must not suppress later prose"
    );
}

/// Capturing fence-shaped text does not authorize retaining invalid openers.
#[rstest]
#[case::span("```code```", "note.[^7]")]
#[case::invalid_info("```lang`", "note.[^7]")]
#[case::valid("```rust", "note.7")]
fn backtick_info_controls_persistent_fence_admission(#[case] opener: &str, #[case] prose: &str) {
    let input = [opener, "note.7"].map(String::from);
    assert_eq!(
        convert_inline_footnotes(&input),
        [opener, prose].map(String::from),
        "only a valid source opener may protect the later reference"
    );
}
