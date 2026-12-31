//! Coverage for recorded scan decisions and their tracing boundary.

use std::{collections::HashMap, ops::Range};

use proptest::prelude::*;
use test_macros::traced_test;

use super::{
    super::{
        DefinitionScanState,
        SkippedCandidate,
        collect_scan_updates,
        numeric_list_policy::NumericListConversion,
    },
    strings,
};

#[test]
fn scan_records_only_real_candidates_and_keeps_early_mapping_decisions() {
    let lines = strings(&["ordinary prose", "1. early", "[^7]: later"]);
    let mut mapping = HashMap::new();
    let mut next = 1;
    let mut state = DefinitionScanState {
        mapping: &mut mapping,
        next_number: &mut next,
        numeric_list_conversion: NumericListConversion::Eligible(0..lines.len()),
        definitions: Vec::new(),
        is_definition_line: vec![false; lines.len()],
        numeric_candidates: Vec::new(),
        skipped: Vec::new(),
    };

    collect_scan_updates(&lines, &mut state);

    assert_eq!(
        state.skipped,
        vec![SkippedCandidate::NoMapping(1)],
        "ordinary prose is not a skipped numeric-list candidate"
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

#[traced_test]
#[test]
fn collection_records_fenced_candidates_without_emitting_tracing_events() {
    let lines = strings(&["```rust", "1. literal", "```", "1. candidate"]);
    let mut mapping = HashMap::new();
    let mut next = 1;
    let mut state = DefinitionScanState {
        mapping: &mut mapping,
        next_number: &mut next,
        numeric_list_conversion: NumericListConversion::Eligible(0..lines.len()),
        definitions: Vec::new(),
        is_definition_line: vec![false; lines.len()],
        numeric_candidates: Vec::new(),
        skipped: Vec::new(),
    };

    collect_scan_updates(&lines, &mut state);

    assert_eq!(
        state.skipped,
        vec![SkippedCandidate::NoMapping(3)],
        "only the candidate after the closing fence is recorded",
    );
    assert!(
        !logs_contain("fence state changed"),
        "scan collection must not emit fence transition events",
    );
}

#[traced_test]
#[test]
fn collection_does_not_log_fence_events_from_definition_bodies() {
    let lines = strings(&["[^7]: ```rust"]);
    let mut mapping = HashMap::new();
    let mut next = 1;
    let mut state = DefinitionScanState {
        mapping: &mut mapping,
        next_number: &mut next,
        numeric_list_conversion: NumericListConversion::Absent,
        definitions: Vec::new(),
        is_definition_line: vec![false; lines.len()],
        numeric_candidates: Vec::new(),
        skipped: Vec::new(),
    };

    collect_scan_updates(&lines, &mut state);

    assert_eq!(
        state.definitions.len(),
        1,
        "the fence-shaped body must pass through definition collection"
    );
    assert_eq!(
        state.definitions.first().map(|row| row.line.as_str()),
        Some("[^1]: ```rust"),
        "nonlogging body tokenization must preserve the rewritten source"
    );
    assert!(
        !logs_contain("fence state changed"),
        "definition-body tokenization must not report fence transitions during collection"
    );

    drop(crate::wrap::tokenize_markdown("```rust"));
    assert!(
        logs_contain("fence state changed"),
        "ordinary tokenization must retain fence transition reporting"
    );
}

#[derive(Clone, Copy)]
enum ScanLine {
    Prose,
    Candidate,
    Definition,
    FenceOpen,
    FencedCandidate,
    FenceClose,
}

fn scan_lines(kinds: &[u8], include_fence: bool, fence_position: usize) -> Vec<(ScanLine, String)> {
    let fence_capacity = if include_fence { 3 } else { 0 };
    let mut rows = Vec::with_capacity(kinds.len() + fence_capacity);
    let fence_at = include_fence.then_some(fence_position.min(kinds.len()));
    for index in 0..=kinds.len() {
        append_fence_at(&mut rows, index, fence_at);
        if let Some(kind) = kinds.get(index) {
            rows.push(scan_line(*kind));
        }
    }
    rows
}

fn append_fence_at(rows: &mut Vec<(ScanLine, String)>, index: usize, fence_at: Option<usize>) {
    if fence_at == Some(index) {
        rows.extend([
            (ScanLine::FenceOpen, "```rust".to_owned()),
            (ScanLine::FencedCandidate, "8. fenced candidate".to_owned()),
            (ScanLine::FenceClose, "```".to_owned()),
        ]);
    }
}

fn scan_line(kind: u8) -> (ScanLine, String) {
    match kind {
        0 => (ScanLine::Prose, "ordinary prose".to_owned()),
        1 => (ScanLine::Candidate, "8. numeric candidate".to_owned()),
        _ => (ScanLine::Definition, "[^7]: later definition".to_owned()),
    }
}

/// Independent state for predicting recorded candidate decisions in the
/// property test. Its policy representation intentionally does not reuse the
/// production `NumericListConversion` type.
struct ExpectedScanState {
    eligible_range: Option<Range<usize>>,
    has_initial_mapping: bool,
    has_definition: bool,
    is_inside_fence: bool,
}

impl ExpectedScanState {
    fn new(policy_kind: u8, range: Range<usize>, has_initial_mapping: bool) -> Self {
        let eligible_range = (policy_kind == 1).then_some(range);
        Self {
            eligible_range,
            has_initial_mapping,
            has_definition: false,
            is_inside_fence: false,
        }
    }

    fn observe_row(&mut self, index: usize, line: ScanLine) -> Option<SkippedCandidate> {
        match line {
            ScanLine::FenceOpen => {
                self.is_inside_fence = true;
                None
            }
            ScanLine::FenceClose => {
                self.is_inside_fence = false;
                None
            }
            ScanLine::Definition if !self.is_inside_fence => {
                self.has_definition = true;
                None
            }
            ScanLine::Candidate => self.candidate_skip(index),
            ScanLine::Prose | ScanLine::FencedCandidate | ScanLine::Definition => None,
        }
    }

    fn candidate_skip(&self, index: usize) -> Option<SkippedCandidate> {
        if self.is_inside_fence {
            return None;
        }
        if !self.policy_allows_row(index) {
            return Some(SkippedCandidate::Policy(index));
        }
        if !self.mapping_exists() {
            return Some(SkippedCandidate::NoMapping(index));
        }
        None
    }

    fn policy_allows_row(&self, index: usize) -> bool {
        self.eligible_range
            .as_ref()
            .is_some_and(|range| range.contains(&index))
    }

    fn mapping_exists(&self) -> bool { self.has_initial_mapping || self.has_definition }
}

fn expected_skips(
    rows: &[(ScanLine, String)],
    mut expectation: ExpectedScanState,
) -> Vec<SkippedCandidate> {
    rows.iter()
        .enumerate()
        .filter_map(|(index, (kind, _))| expectation.observe_row(index, *kind))
        .collect()
}

proptest! {
    #[test]
    fn scan_records_generated_candidate_decisions_in_source_order(
        row_kinds in prop::collection::vec(0_u8..3, 0..16),
        policy_kind in 0_u8..3,
        range_start in 0_usize..17,
        range_length in 0_usize..17,
        mapping_pairs in prop::collection::vec((1_u8..20, 1_u8..20), 0..5),
        include_fence in any::<bool>(),
        fence_position in 0_usize..17,
    ) {
        let rows = scan_lines(&row_kinds, include_fence, fence_position);
        let lines = rows.iter().map(|(_, line)| line.clone()).collect::<Vec<_>>();
        let range_end = range_start.saturating_add(range_length);
        let range = range_start..range_end;
        let numeric_list_conversion = match policy_kind {
            0 => NumericListConversion::Absent,
            1 => NumericListConversion::Eligible(range),
            _ => NumericListConversion::SuppressedByExistingBlock(range),
        };
        let mut mapping = mapping_pairs.into_iter().map(|(source, target)| {
            (usize::from(source), usize::from(target))
        }).collect::<HashMap<_, _>>();
        let has_initial_mapping = !mapping.is_empty();
        let mut next_number = mapping.values().copied().max().unwrap_or(0) + 1;
        let mut state = DefinitionScanState {
            mapping: &mut mapping,
            next_number: &mut next_number,
            numeric_list_conversion,
            definitions: Vec::new(),
            is_definition_line: vec![false; lines.len()],
            numeric_candidates: Vec::new(),
            skipped: Vec::new(),
        };

        collect_scan_updates(&lines, &mut state);

        let expected = expected_skips(
            &rows,
            ExpectedScanState::new(policy_kind, range_start..range_end, has_initial_mapping),
        );
        prop_assert_eq!(
            &state.skipped,
            &expected,
            "recorded decisions must match the independent row model",
        );
        prop_assert!(
            state.skipped.len() <= rows.iter().filter(|(kind, _)| matches!(kind, ScanLine::Candidate)).count(),
            "skip records must not outnumber generated numeric candidates",
        );
    }
}
