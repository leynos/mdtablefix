//! Tests for trailing footnote-list recognition and conversion. Production
//! prefix checks receive starts derived from the same line slice; the
//! out-of-range cases below exercise their explicit helper outcomes directly.

use proptest::prelude::*;
use regex::Regex;
use rstest::rstest;

use super::{
    MatchedLine,
    convert_block,
    has_existing_footnote_block,
    has_h2_heading_before,
    rewrite_footnote_line,
    rewrite_or_preserve_footnote_line,
};

#[test]
fn convert_block_leaves_unqualified_trailing_text_unchanged() {
    let mut lines = vec!["## Footnotes".to_owned(), "ordinary prose".to_owned()];
    let original = lines.clone();

    convert_block(&mut lines);

    assert_eq!(
        lines, original,
        "ordinary trailing prose must not be changed into a footnote block"
    );
}

#[rstest]
#[case(strings(&["## Footnotes"]), usize::MAX)]
#[case(strings(&["## Footnotes", "ordinary prose"]), 3)]
fn list_context_queries_report_out_of_range_starts(
    #[case] lines: Vec<String>,
    #[case] start: usize,
) {
    assert_eq!(
        has_h2_heading_before(&lines, start),
        None,
        "an unavailable prefix must be reported explicitly for heading checks"
    );
    assert_eq!(
        has_existing_footnote_block(&lines, start),
        None,
        "an unavailable prefix must be reported explicitly for definition checks"
    );
}

#[test]
fn missing_list_capture_is_reported_without_inventing_a_definition() {
    let text = "1. note";
    let regex = Regex::new(r"(?P<indent> *)(?P<num>\d+)\.").expect("the test regex must compile");
    let captures = regex
        .captures(text)
        .expect("the test regex must produce a controlled match");
    let matched = MatchedLine::new(text, &captures);

    assert_eq!(
        matched.separator_after_number(),
        None,
        "a missing required body capture must reject the separator"
    );
    assert_eq!(
        rewrite_footnote_line(&matched, 1),
        None,
        "a missing required body capture must reject the generated definition"
    );
    let (replacement, used_fallback) = rewrite_or_preserve_footnote_line(&matched, "1.", 1);
    assert_eq!(
        replacement, "1.",
        "a missing required capture must preserve the matched source text"
    );
    assert!(
        used_fallback,
        "a missing capture must be recorded as a fallback"
    );
}

proptest! {
    #[test]
    fn convert_block_rewrites_generated_eligible_lists(
        items in proptest::collection::vec(
            (1usize..=30, "[a-zA-Z0-9]{1,16}"),
            1..=8,
        ),
    ) {
        let mut actual = vec!["## Footnotes".to_owned()];
        actual.extend(items.iter().map(|(number, body)| format!("{number}. {body}")));

        let mut expected = vec!["## Footnotes".to_owned()];
        expected.extend(
            items
                .iter()
                .enumerate()
                .map(|(index, (_, body))| format!("[^{}]: {body}", index + 1)),
        );

        convert_block(&mut actual);

        prop_assert_eq!(
            actual,
            expected,
            "eligible trailing list items must become sequential footnote definitions"
        );
    }
}

fn strings(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }
