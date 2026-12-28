//! Direct coverage for the definition-scanning helpers in
//! [`super`](super).

use std::collections::HashMap;

use rstest::rstest;

use super::{
    DefinitionLine,
    assign_new_number,
    collect_definition_updates,
    definition_segment_end,
    numeric_list_policy::NumericListConversion,
    rewrite_definition_headers,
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
#[case(NumericListConversion::Absent, 2, false)]
#[case(NumericListConversion::Eligible(1..4), 0, false)]
#[case(NumericListConversion::Eligible(1..4), 1, true)]
#[case(NumericListConversion::Eligible(1..4), 3, true)]
#[case(NumericListConversion::Eligible(1..4), 4, false)]
#[case(NumericListConversion::SuppressedByExistingBlock(1..4), 0, false)]
#[case(NumericListConversion::SuppressedByExistingBlock(1..4), 1, false)]
#[case(NumericListConversion::SuppressedByExistingBlock(1..4), 3, false)]
#[case(NumericListConversion::SuppressedByExistingBlock(1..4), 4, false)]
fn numeric_list_conversion_policy_controls_candidate_rows(
    #[case] policy: NumericListConversion,
    #[case] index: usize,
    #[case] expected: bool,
) {
    assert_eq!(
        policy.allows_row(index),
        expected,
        "policy {policy:?} should allow row {index} to match {expected}"
    );
}

#[test]
fn absent_candidate_range_cannot_be_suppressed() {
    let policy = NumericListConversion::from_candidate_range(None, true);

    assert_eq!(
        policy,
        NumericListConversion::Absent,
        "a missing candidate range must stay absent even when suppression applies"
    );
}

#[test]
fn existing_definition_block_suppresses_candidate_range() {
    let policy = NumericListConversion::from_candidate_range(Some(2..5), true);

    assert_eq!(
        policy,
        NumericListConversion::SuppressedByExistingBlock(2..5),
        "an existing definition block must name the suppressed candidate range"
    );
}

#[test]
fn candidate_range_without_existing_definition_block_is_eligible() {
    let policy = NumericListConversion::from_candidate_range(Some(2..5), false);

    assert_eq!(
        policy,
        NumericListConversion::Eligible(2..5),
        "an unblocked candidate range must be eligible for promotion"
    );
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

    assert_eq!(definition_segment_end(&lines, 0, lines.len()), 3);
}

#[test]
fn collect_definition_updates_rewrites_existing_definitions() {
    let lines = strings(&["Reference.[^7]", "", "[^7]: Existing"]);
    let mut mapping = HashMap::from([(7, 1)]);

    let updates = collect_definition_updates(&lines, &mut mapping);

    assert_eq!(updates.is_definition_line, vec![false, false, true]);
    assert_eq!(
        updates
            .definitions
            .iter()
            .map(|definition| definition.line.as_str())
            .collect::<Vec<_>>(),
        vec!["[^1]: Existing"]
    );
}

/// The item a reference reaches takes its number; the items it does not reach
/// take the pool in the order they were written, so the block still reads the
/// way the list was authored once it is sorted.
#[rstest]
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
fn collect_definition_updates_numbers_numeric_candidates(
    #[case] lines: Vec<String>,
    #[case] expected_flags: Vec<bool>,
    #[case] expected_lines: Vec<&str>,
) {
    let mut mapping = HashMap::from([(7, 1)]);

    let updates = collect_definition_updates(&lines, &mut mapping);

    assert_eq!(updates.is_definition_line, expected_flags);
    assert_eq!(
        updates
            .definitions
            .iter()
            .map(|definition| definition.line.as_str())
            .collect::<Vec<_>>(),
        expected_lines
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

    rewrite_definition_headers(&mut lines, &definitions);

    assert_eq!(lines, strings(&["[^1]: New", "text"]));
}

#[rstest]
#[case(1)]
#[case(5)]
fn scan_records_skips_before_later_definitions(#[case] prose_rows: usize) {
    use super::{DefinitionScanState, SkippedCandidate, collect_scan_updates};

    let mut lines = vec!["prose".to_owned(); prose_rows];
    lines.extend(strings(&["1. early", "[^7]: later"]));
    let mut mapping = HashMap::new();
    let mut next = 1;
    let mut state = DefinitionScanState {
        mapping: &mut mapping,
        next_number: &mut next,
        numeric_list_conversion: NumericListConversion::Eligible(prose_rows..lines.len()),
        definitions: Vec::new(),
        is_definition_line: vec![false; lines.len()],
        numeric_candidates: Vec::new(),
        skipped: Vec::new(),
    };

    collect_scan_updates(&lines, &mut state);

    let mut expected = (0..prose_rows)
        .map(SkippedCandidate::Policy)
        .collect::<Vec<_>>();
    expected.push(SkippedCandidate::NoMapping(prose_rows));
    assert_eq!(
        state.skipped, expected,
        "preserve each decision in source order"
    );
    assert_eq!(
        state.mapping.get(&7),
        Some(&1),
        "the later definition creates a mapping"
    );
    assert!(
        state.numeric_candidates.is_empty(),
        "the earlier candidate stays skipped"
    );
}
