//! Direct coverage for the definition-scanning helpers in
//! [`super`](super). Production scan indices come from enumerating the same
//! source slice and the bitmap is assembled from those indices after scanning.
//! Numeric-candidate captures come from matching each line. Invalid indices
//! and ranges below exercise helper contracts with synthetic inputs rather
//! than caller-reachable states.

use std::collections::HashMap;

use proptest::prelude::*;
use rstest::rstest;

use super::{
    DefinitionLine,
    DefinitionLineIndexError,
    collect_definition_updates,
    definition_segment_end,
    numeric_candidate_from_line,
    rewrite_definition_headers,
    scan::{assign_new_number, should_convert_numeric_line},
};

fn strings(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }

#[test]
fn assign_new_number_reuses_existing_mapping() {
    let mut mapping = HashMap::from([(7, 2)]);
    let mut next_number = 3;

    assert_eq!(assign_new_number(&mut mapping, 7, &mut next_number), 2);
    assert_eq!(assign_new_number(&mut mapping, 9, &mut next_number), 3);
    assert_eq!(mapping.get(&9), Some(&3));
    assert_eq!(next_number, 4);
}

#[rstest]
#[case(2, Some((1, 4)), false, true)]
#[case(4, Some((1, 4)), false, false)]
#[case(2, Some((1, 4)), true, false)]
#[case(2, None, false, false)]
fn should_convert_numeric_line_respects_range_and_skip_flag(
    #[case] index: usize,
    #[case] range: Option<(usize, usize)>,
    #[case] skip: bool,
    #[case] expected: bool,
) {
    assert_eq!(should_convert_numeric_line(index, range, skip), expected);
}

#[test]
fn definition_segment_end_includes_continuations_and_separating_blanks() {
    let lines = strings(&[
        "[^1]: First",
        "    continuation",
        "",
        "still part",
        "[^2]: Second",
    ]);

    assert_eq!(
        definition_segment_end(&lines, 0, lines.len()),
        Some(3),
        "the valid definition segment end must be returned explicitly"
    );
}

#[rstest]
#[case::empty_segment(1, 1)]
#[case::block_past_input(0, 6)]
fn definition_segment_end_reports_unavailable_ranges(
    #[case] start: usize,
    #[case] block_end: usize,
) {
    let lines = strings(&["[^1]: Note", "    continuation"]);

    assert_eq!(
        definition_segment_end(&lines, start, block_end),
        None,
        "an unavailable definition segment range must be reported explicitly"
    );
}

/// Explicit definitions keep referenced numbers; unreferenced candidates take
/// the available numbers in the order they were written.
#[rstest]
#[case::existing_definition(
    strings(&["Reference.[^7]", "", "[^7]: Existing"]),
    vec![false, false, true],
    vec!["[^1]: Existing"]
)]
#[case::single_candidate(
    strings(&["Reference.[^7]", "", "9. Numeric note"]),
    vec![false, false, true],
    vec!["[^2]: Numeric note"]
)]
#[case::scan_order(
    strings(&[
        "Reference.[^7]",
        "",
        "1. First note",
        "2. Second note",
        "7. Seventh note",
    ]),
    vec![false, false, true, true, true],
    vec!["[^2]: First note", "[^3]: Second note", "[^1]: Seventh note"]
)]
fn collect_definition_updates_rewrites_expected_definition_lines(
    #[case] lines: Vec<String>,
    #[case] expected_flags: Vec<bool>,
    #[case] expected_lines: Vec<&str>,
) {
    let mut mapping = HashMap::from([(7, 1)]);

    let updates = collect_definition_updates(&lines, &mut mapping)
        .expect("a scan over its source lines must produce in-range definition indices");

    assert_eq!(
        updates.is_definition_line, expected_flags,
        "the bitmap must mark exactly the rewritten definition rows"
    );
    assert_eq!(
        updates
            .definitions
            .iter()
            .map(|definition| definition.line.as_str())
            .collect::<Vec<_>>(),
        expected_lines,
        "each explicit or promoted definition must receive its expected label and body"
    );
}

#[test]
fn rewrite_definition_headers_updates_only_known_definition_lines() {
    let mut lines = strings(&["[^7]: Old", "text"]);
    let definitions = vec![DefinitionLine {
        index: 0,
        new_number: 1,
        line: "[^1]: New".to_owned(),
    }];

    let outcome = rewrite_definition_headers(&mut lines, &definitions);

    assert_eq!(outcome, Ok(()), "the valid rewrite plan must be applied");
    assert_eq!(lines, strings(&["[^1]: New", "text"]));
}

#[rstest]
#[case::unicode_whitespace("7.\u{2003}Footnote", "\u{2003}", "Footnote")]
#[case::ascii_whitespace("12:  Footnote", "  ", "Footnote")]
fn numeric_candidate_retains_valid_separator_boundaries(
    #[case] line: &str,
    #[case] expected_whitespace: &str,
    #[case] expected_rest: &str,
) {
    let candidate = numeric_candidate_from_line(line, 4);

    assert_eq!(
        candidate.as_ref().map(|candidate| candidate.index),
        Some(4),
        "a matched numeric footnote should retain its source row"
    );
    assert_eq!(
        candidate
            .as_ref()
            .map(|candidate| candidate.whitespace.as_str()),
        Some(expected_whitespace),
        "the separator whitespace should be sliced at character boundaries"
    );
    assert_eq!(
        candidate.as_ref().map(|candidate| candidate.rest.as_str()),
        Some(expected_rest),
        "the text after the separator should be retained"
    );
}

#[rstest]
#[case(2)]
#[case(usize::MAX)]
fn rewrite_definition_headers_reports_out_of_range_indices(#[case] index: usize) {
    let mut lines = strings(&["[^7]: Old", "text"]);
    let definitions = vec![
        DefinitionLine {
            index: 0,
            new_number: 1,
            line: "[^1]: New".to_owned(),
        },
        DefinitionLine {
            index,
            new_number: 2,
            line: "[^2]: New".to_owned(),
        },
    ];

    let outcome = rewrite_definition_headers(&mut lines, &definitions);

    assert_eq!(
        outcome,
        Err(DefinitionLineIndexError { index, lines: 2 }),
        "an unavailable rewrite row must be reported"
    );
    assert_eq!(
        lines,
        strings(&["[^7]: Old", "text"]),
        "an unavailable definition row must leave all lines unchanged"
    );
}

proptest! {
    #[test]
    fn collect_definition_updates_keeps_bitmap_and_indices_aligned(
        lines in proptest::collection::vec(any::<String>(), 0..=24),
        mapping_entries in proptest::collection::vec(
            (1usize..=30, 1usize..=30),
            0..=8,
        ),
    ) {
        let mut mapping = mapping_entries.into_iter().collect::<HashMap<_, _>>();
        let updates = collect_definition_updates(&lines, &mut mapping)
            .expect("a scan over its source lines must produce in-range definition indices");

        prop_assert_eq!(
            updates.is_definition_line.len(),
            lines.len(),
            "the definition bitmap must have one flag per source line"
        );
        for definition in &updates.definitions {
            prop_assert!(
                definition.index < lines.len(),
                "definition index {} must be in bounds for {} source lines",
                definition.index,
                lines.len()
            );
            prop_assert_eq!(
                updates.is_definition_line.get(definition.index).copied(),
                Some(true),
                "every rewrite plan must point to a marked definition line"
            );
        }
        for (index, is_definition) in updates.is_definition_line.iter().enumerate() {
            let has_rewrite = updates.definitions.iter().any(|definition| definition.index == index);
            prop_assert_eq!(
                *is_definition,
                has_rewrite,
                "bitmap row {} must agree with the rewrite plan",
                index
            );
        }
    }

    #[test]
    fn numeric_candidate_handles_arbitrary_unicode_without_panicking(
        line in any::<String>(),
        index in any::<usize>(),
    ) {
        let candidate = numeric_candidate_from_line(&line, index);
        prop_assert!(
            candidate.is_none_or(|candidate| candidate.index == index),
            "a parsed candidate must retain the supplied row index"
        );
    }
}
