//! Test-only property-test companion to the `fences` module.
//!
//! These tests generate syntactically valid fence lines to verify the private
//! `Strategy` dispatch contract independently of matched-block tracking.
//! They also compare `rewrite_marker` under `Strategy::Compress` with
//! structural recognition in `crate::wrap` and check that `compress_fences`
//! preserves literal regions even when a line resembles a closing marker.
//!
//! Kani is deliberately not used: the project has no Kani dev-dependency or
//! harness infrastructure, while these generated cases cover both finite
//! strategy states across the bounded marker lengths relevant to this module.

use proptest::{prelude::*, strategy::Strategy as ProptestStrategy};

use super::{
    attach_orphan_specifiers,
    compress::{Strategy, rewrite_marker},
};

fn fence_line_strategy() -> impl ProptestStrategy<Value = (String, String, char, usize, String)> {
    (
        prop::collection::vec(Just(' '), 0..=8),
        prop_oneof![Just('`'), Just('~')],
        3_usize..=10,
        prop_oneof![
            Just(String::new()),
            Just("null".to_owned()),
            Just("NULL".to_owned()),
            Just("Null".to_owned()),
            "[a-z][a-z0-9_+.-]{0,8}".prop_filter("excludes null language variants", |language| {
                !language.eq_ignore_ascii_case("null")
            }),
        ],
    )
        .prop_map(|(indent, marker, marker_length, language)| {
            let indent: String = indent.into_iter().collect();
            let marker_run: String = std::iter::repeat_n(marker, marker_length).collect();
            let line = format!("{indent}{marker_run}{language}");
            (line, indent, marker, marker_length, language)
        })
}

proptest! {
    #[test]
    fn compress_writes_three_backticks_and_preserves_indent_and_language(
        (line, indent, _marker, _marker_length, language) in fence_line_strategy(),
    ) {
        let rewritten = rewrite_marker(&line, Strategy::Compress).expect("generated fence matches");

        let expected_language = if language.eq_ignore_ascii_case("null") {
            ""
        } else {
            &language
        };

        prop_assert_eq!(rewritten, format!("{indent}```{expected_language}"));
    }

    #[test]
    fn preserve_retains_the_original_marker_run(
        (line, indent, marker, marker_length, language) in fence_line_strategy(),
    ) {
        let rewritten = rewrite_marker(&line, Strategy::Preserve).expect("generated fence matches");
        let expected_marker: String = std::iter::repeat_n(marker, marker_length).collect();

        let expected_language = if language.eq_ignore_ascii_case("null") {
            ""
        } else {
            &language
        };

        prop_assert_eq!(rewritten, format!("{indent}{expected_marker}{expected_language}"));
    }

    #[test]
    fn rewriting_is_idempotent(
        (line, _indent, _marker, _marker_length, _language) in fence_line_strategy(),
    ) {
        for strategy in [Strategy::Compress, Strategy::Preserve] {
            let once = rewrite_marker(&line, strategy).expect("generated fence matches");
            let twice = rewrite_marker(&once, strategy).expect("rewritten fence matches");

            prop_assert_eq!(twice, once);
        }
    }
}

/// The production canonical break cannot become an orphan language specifier.
#[test]
fn canonical_break_stays_structural_before_a_fence() {
    let break_line = crate::breaks::canonical_break().to_string();
    let input = vec![
        break_line,
        "```".to_string(),
        "body".to_string(),
        "```".to_string(),
    ];

    assert_eq!(attach_orphan_specifiers(&input), input);
}

#[rstest::rstest]
#[case("~~~rust", true)]
#[case("~~~ rust linenums", false)]
#[case("~~~{.rust}", false)]
#[case("~~~\u{a0}", true)]
fn rewriting_is_narrower_than_structural_recognition(#[case] line: &str, #[case] rewritable: bool) {
    assert!(
        crate::wrap::is_fence(line).is_some(),
        "structural opener: {line:?}"
    );
    assert_eq!(
        rewrite_marker(line, Strategy::Compress).is_some(),
        rewritable,
        "the renderer must only rewrite supported info strings for {line:?}"
    );
}

#[test]
fn compress_fences_preserves_a_rewritable_literal_with_a_unicode_tail() {
    use crate::wrap::{Region, classify_regions};

    let interior = "~~~\u{a0}";
    assert_eq!(
        rewrite_marker(interior, Strategy::Compress).as_deref(),
        Some("```"),
        "the renderer alone would change this line"
    );
    let input = ["~~~rust", interior, "payload", "~~~", "after"].map(String::from);
    let regions = classify_regions(&input);
    assert_eq!(
        regions,
        [
            Region::Delim,
            Region::Literal,
            Region::Literal,
            Region::Delim,
            Region::Prose
        ],
        "the non-breaking space prevents closure until the bare marker"
    );
    let output = crate::compress_fences(&input);
    assert_eq!(
        output.get(1).map(String::as_str),
        Some(interior),
        "compression must leave the interior line byte-for-byte unchanged"
    );
    assert_eq!(
        classify_regions(&output),
        regions,
        "compression must preserve the source regions"
    );
}
