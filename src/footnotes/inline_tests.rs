//! Tests for the inline footnote conversion helper's checked input boundary.

use proptest::prelude::*;
use regex::Regex;
use test_macros::traced_test;

use super::{
    super::{convert_inline_footnotes, convert_inline_footnotes_inner},
    COLON_FN_RE,
    INLINE_FN_RE,
    build_footnote,
    capture_parts,
    rewrite_colon_footnote,
    rewrite_or_preserve_match,
};

#[test]
fn missing_inline_capture_preserves_the_original_match() {
    let text = "Note.2 ";
    let regex = Regex::new(r"(?P<pre>[^0-9])(?P<punc>[.!?);:])(?P<style>[*_]*)(?P<num>\d+)")
        .expect("the test regex must compile");
    let captures = regex
        .captures(text)
        .expect("the test regex must produce a controlled match");
    let matched = captures
        .get(0)
        .expect("the test regex must expose its whole match")
        .as_str();

    let parts = capture_parts(&captures);
    assert!(
        parts.is_none(),
        "the absent boundary capture must reject the parts"
    );

    let (replacement, used_fallback) =
        rewrite_or_preserve_match(matched, parts.map(build_footnote));
    assert_eq!(
        replacement, matched,
        "a missing required capture must preserve the matched source text"
    );
    assert!(
        used_fallback,
        "a missing capture must be recorded as a fallback"
    );
}

#[test]
fn missing_colon_capture_preserves_the_original_match() {
    let text = " 2: ";
    let regex = Regex::new(
        r"(?P<pre>^|[^0-9])\s+(?P<style>[*_]*)(?P<num>\d+)\s*:(?P<boundary>\s|[[:punct:]]|$)",
    )
    .expect("the test regex must compile");
    let captures = regex
        .captures(text)
        .expect("the test regex must produce a controlled match");
    let whole = captures
        .get(0)
        .expect("the test regex must expose its whole match");
    let matched = whole.as_str();

    let rewrite = rewrite_colon_footnote(&captures, matched, whole.start());
    assert!(
        rewrite.is_none(),
        "the absent colon capture must reject the rewrite"
    );

    let (replacement, used_fallback) = rewrite_or_preserve_match(matched, rewrite);
    assert_eq!(
        replacement, matched,
        "a missing required capture must preserve the matched source text"
    );
    assert!(
        used_fallback,
        "a missing capture must be recorded as a fallback"
    );
}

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

proptest! {
    #[test]
    fn convert_inline_handles_arbitrary_text_without_panicking(text in any::<String>()) {
        let _converted = super::convert_inline(&text);
    }

    #[test]
    fn convert_inline_preserves_text_without_reference_matches(text in any::<String>()) {
        prop_assume!(!INLINE_FN_RE.is_match(&text));
        prop_assume!(!COLON_FN_RE.is_match(&text));

        prop_assert_eq!(
            super::convert_inline(&text),
            text,
            "text outside both inline reference patterns must remain unchanged"
        );
    }

    #[test]
    fn convert_inline_footnotes_preserves_line_count(
        lines in proptest::collection::vec(any::<String>(), 0..=24),
    ) {
        let converted = convert_inline_footnotes(&lines);

        prop_assert_eq!(
            converted.len(),
            lines.len(),
            "inline conversion must preserve the number of source lines"
        );
    }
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
