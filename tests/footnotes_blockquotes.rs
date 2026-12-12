//! End-to-end snapshot tests for blockquoted footnote behaviour.
//!
//! Each case runs the public `convert_footnotes` pipeline over a document whose
//! definitions or fenced text sit behind blockquote markers, and pins the
//! observable output in `tests/snapshots`. The cases live here rather than in
//! `tests/footnotes.rs` so the main footnote integration file stays within the
//! repository's line limit.

use mdtablefix::convert_footnotes;
use rstest::rstest;

/// Asserts the pinned output of one blockquoted footnote document.
fn blockquote_snapshot(name: &str, lines: &[&str]) {
    let input: Vec<String> = lines.iter().map(|line| (*line).to_string()).collect();
    insta::with_settings!(
        {
            snapshot_path => "snapshots",
            prepend_module_to_snapshot => false,
        },
        { insta::assert_snapshot!(name, convert_footnotes(&input).join("\n")) }
    );
}

#[rstest]
#[case::single_blockquote_definition(
    "footnotes_single_blockquote_definition",
    &["Reference.[^9]", "", "> [^9]: First", "> [^3]: Second"]
)]
#[case::nested_blockquote_definition(
    "footnotes_nested_blockquote_definition",
    &["Reference.[^9]", "", "> > [^9]: First", "> > [^3]: Second"]
)]
#[case::mixed_blockquote_depths(
    "footnotes_mixed_blockquote_depths",
    &[
        "First reference.[^9]",
        "Second reference.[^3]",
        "",
        "> [^3]: Second",
        "> > [^9]: First"
    ]
)]
#[case::blockquoted_fence_keeps_footnote_like_text(
    "footnotes_blockquoted_fence_keeps_footnote_like_text",
    &[
        "> ```",
        "> [^9]: Fenced text",
        "> ```",
        "## Footnotes",
        "1. Converted list item"
    ]
)]
#[case::existing_blockquote_definition_skips_conversion(
    "footnotes_existing_blockquote_definition_skips_conversion",
    &["> [^1]: Old", "## Footnotes", " 2. New"]
)]
#[case::existing_nested_blockquote_definition_skips_conversion(
    "footnotes_existing_nested_blockquote_definition_skips_conversion",
    &["> > [^1]: Old", "## Footnotes", " 2. New"]
)]
fn footnotes_snapshot_blockquotes(#[case] name: &str, #[case] lines: &[&str]) {
    blockquote_snapshot(name, lines);
}
