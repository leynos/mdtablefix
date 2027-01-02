//! Exercise the production emitter and its interaction with rescanning.
//!
//! Use these tests to check the examples shared with the Verus specification,
//! generated prose inputs, and literal-region stability. The tests call
//! `replace_dot_runs` and `replace_ellipsis`, which connect the scalar emitter
//! to production segmentation and whole-document literal protection.

use proptest::prelude::*;
use rstest::rstest;

use super::{protected::literal_spans, replace_dot_runs, replace_ellipsis};

#[rstest]
#[case("a....b", "a….b")]
#[case("......", "……")]
#[case("..", "..")]
#[case(".....", "…..")]
fn emits_the_specification_witnesses(#[case] source: &str, #[case] expected: &str) {
    let mut out = String::new();
    replace_dot_runs(source, &mut out);
    assert_eq!(out, expected, "wrong emission for {source:?}");
}

proptest! {
    #[test]
    fn prose_matches_non_overlapping_substitution(
        source in prop::collection::vec(prop_oneof![Just('.'), any::<char>()], 0..256),
    ) {
        let text = source.into_iter().collect::<String>();
        let mut once = String::new();
        replace_dot_runs(&text, &mut once);
        prop_assert_eq!(&once, &text.replace("...", "…"));
        let mut twice = String::new();
        replace_dot_runs(&once, &mut twice);
        prop_assert_eq!(twice, once);
    }

    #[test]
    fn rescanning_keeps_literal_ranges(
        left in 3_usize..100,
        right in 3_usize..100,
        literal in prop::sample::select(vec![
            "https://example.org/a...b",
            "../a...b",
            "C:/file...name",
            "[text...](target...)",
            "![alt...](image...)",
            "<https://example.org/a...b>",
        ]),
    ) {
        let prefix = format!("界{} ", ".".repeat(left));
        let input = format!("{prefix}{literal} {}", ".".repeat(right));
        let before = literal_spans(&input);
        prop_assert_eq!(before.len(), 1);
        let expected = prefix.len()..prefix.len() + literal.len();
        prop_assert_eq!(before.first(), Some(&expected));
        let once = replace_ellipsis(std::slice::from_ref(&input));
        let [line] = once.as_slice() else {
            return Err(TestCaseError::fail("one input line should produce one output line"));
        };
        prop_assert_ne!(line, &input);
        prop_assert_eq!(literal_spans(line), before);
        prop_assert!(line.contains(literal));
        prop_assert_eq!(replace_ellipsis(&once), once);
    }
}

#[test]
fn an_unmatched_long_fence_still_protects_the_tail_after_rescanning() {
    let source = ["before...", "````", "```", "literal..."].map(str::to_owned);
    let once = replace_ellipsis(&source);
    assert_eq!(
        once,
        ["before…", "````", "```", "literal..."],
        "a shorter marker must not close the outer fence"
    );
    assert_eq!(
        replace_ellipsis(&once),
        once,
        "rescanning must retain the fence"
    );
}

#[test]
fn inserting_an_ellipsis_can_unescape_an_autolink() {
    let source = r"\<https://example.org/a...b>";
    let inserted = r"\…<https://example.org/a...b>";
    assert!(
        literal_spans(source).is_empty(),
        "the escaped opener must start outside literal regions"
    );
    let spans = literal_spans(inserted);
    assert_eq!(
        spans.first().and_then(|span| inserted.get(span.clone())),
        Some("<https://example.org/a...b>"),
        "insertion without consuming dots can change recognition"
    );
}
