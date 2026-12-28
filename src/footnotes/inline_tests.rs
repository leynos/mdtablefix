//! Tests for the inline footnote conversion helper's checked input boundary.

use test_macros::traced_test;

use super::super::convert_inline_footnotes_inner;

#[test]
fn missing_setext_flags_do_not_skip_inline_conversion() {
    let lines = vec!["See the note.2".to_owned()];

    let actual = convert_inline_footnotes_inner(&lines, Some(&[]));

    assert_eq!(
        actual,
        ["See the note.[^2]".to_owned()],
        "a missing Setext flag must leave the line eligible for conversion"
    );
}

#[traced_test]
#[test]
fn setext_flag_length_mismatch_emits_content_free_debug_event() {
    let lines = vec!["private footnote content.2".to_owned()];

    let actual = super::super::convert_inline_footnotes_inner(&lines, Some(&[]));

    assert_eq!(
        actual,
        ["private footnote content.[^2]".to_owned()],
        "a missing Setext flag must not suppress ordinary inline conversion"
    );
    assert!(
        logs_contain("Setext text bitmap length mismatch"),
        "the mismatched Setext bitmap must emit a debug event"
    );
    assert!(
        logs_contain("lines=1"),
        "the event must report the input line count"
    );
    assert!(
        logs_contain("setext_flags=0"),
        "the event must report the bitmap length"
    );
    assert!(
        !logs_contain("private footnote content"),
        "the event must not expose source content"
    );
}
