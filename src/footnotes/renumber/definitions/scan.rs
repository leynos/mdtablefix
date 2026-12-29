//! Definition discovery and numeric-list promotion for footnote renumbering.
//!
//! The parent module owns the rewrite-plan types and shared segment boundary;
//! this module owns the stateful scan that constructs definition updates.

use std::collections::HashMap;

use tracing::{debug, trace};

use super::{
    super::{
        FOOTNOTE_LINE_RE,
        footnote_block_range,
        has_existing_footnote_block,
        parse_definition,
        rewrite_tokens,
    },
    DefinitionLine,
    DefinitionLineIndexError,
    DefinitionUpdates,
    NumericCandidate,
};
use crate::wrap::FenceTracker;

/// Mutable state shared by definition scanning and candidate finalisation.
///
/// Rewrite plans retain source indices; the matching line bitmap is assembled
/// from those plans after scanning so its alignment is checked at one boundary.
struct DefinitionScanState<'a> {
    /// Mapping from source footnote numbers to their sequential replacements.
    mapping: &'a mut HashMap<usize, usize>,
    /// Next sequential number available to a newly discovered definition.
    next_number: &'a mut usize,
    /// Trailing ordered-list range eligible for promotion into definitions.
    numeric_list_range: Option<(usize, usize)>,
    /// Whether an existing definition block disables numeric-list promotion.
    skip_numeric_conversion: bool,
    /// Rewrite plans for explicit and promoted definition headers.
    definitions: Vec<DefinitionLine>,
    /// Numeric-list candidates held until explicit mappings are assigned.
    numeric_candidates: Vec<NumericCandidate>,
}

/// Returns the existing mapping for `number`, or assigns the next free number.
pub(super) fn assign_new_number(
    mapping: &mut HashMap<usize, usize>,
    number: usize,
    next_number: &mut usize,
) -> usize {
    if let Some(&mapped) = mapping.get(&number) {
        mapped
    } else {
        let assigned = *next_number;
        *next_number += 1;
        mapping.insert(number, assigned);
        assigned
    }
}

/// Checks whether a row belongs to the eligible numeric-list range.
pub(super) fn should_convert_numeric_line(
    index: usize,
    numeric_range: Option<(usize, usize)>,
    skip_numeric_conversion: bool,
) -> bool {
    !skip_numeric_conversion
        && numeric_range.is_some_and(|(start, end)| index >= start && index < end)
}

/// Builds a rewritten definition header from parsed source parts.
fn definition_line_from_parts(
    index: usize,
    parts: super::super::parsing::DefinitionParts<'_>,
    mapping: &mut HashMap<usize, usize>,
    next_number: &mut usize,
) -> DefinitionLine {
    let new_number = assign_new_number(mapping, parts.number, next_number);
    let rewritten_rest = rewrite_tokens(parts.rest, mapping);
    let mut line = String::with_capacity(parts.prefix.len() + rewritten_rest.len() + 8);
    line.push_str(parts.prefix);
    let header = format!("[^{new_number}]:");
    line.push_str(&header);
    line.push_str(&rewritten_rest);
    DefinitionLine {
        index,
        new_number,
        line,
    }
}

/// Parses `line` at `index` into a numeric-list candidate when its captures fit.
pub(in crate::footnotes::renumber) fn numeric_candidate_from_line(
    line: &str,
    index: usize,
) -> Option<NumericCandidate> {
    let caps = FOOTNOTE_LINE_RE.captures(line)?;
    let indent = caps.name("indent")?.as_str().to_owned();
    let num_match = caps.name("num")?;
    let rest_match = caps.name("rest")?;
    let number = num_match.as_str().parse::<usize>().ok()?;
    let rest = rest_match.as_str().to_owned();
    let separator_start = num_match.end().checked_add(1)?;
    let rest_start = rest_match.start();
    if !capture_boundaries_are_ordered(separator_start, rest_start, line.len()) {
        return None;
    }
    let whitespace = line.get(separator_start..rest_start)?;
    Some(NumericCandidate {
        index,
        number,
        indent,
        whitespace: whitespace.to_owned(),
        rest,
    })
}

/// Reports whether the numeric captures bound a valid separator slice.
fn capture_boundaries_are_ordered(
    separator_start: usize,
    rest_start: usize,
    line_len: usize,
) -> bool {
    separator_start <= rest_start && separator_start <= line_len && rest_start <= line_len
}

/// Collects one parsed definition into the scan state.
fn collect_explicit_definition(
    line: &str,
    index: usize,
    state: &mut DefinitionScanState<'_>,
) -> bool {
    let Some(parts) = parse_definition(line) else {
        return false;
    };
    state.definitions.push(definition_line_from_parts(
        index,
        parts,
        state.mapping,
        state.next_number,
    ));
    true
}

/// Collects an eligible numeric-list item after explicit definitions.
fn collect_numeric_candidate(line: &str, index: usize, state: &mut DefinitionScanState<'_>) {
    if !should_convert_numeric_line(
        index,
        state.numeric_list_range,
        state.skip_numeric_conversion,
    ) {
        trace!(
            index,
            numeric_list_range = ?state.numeric_list_range,
            skip_numeric_conversion = state.skip_numeric_conversion,
            "skipping numeric footnote candidate conversion"
        );
        return;
    }
    if state.mapping.is_empty() && state.definitions.is_empty() {
        trace!(
            index,
            "skipping numeric footnote candidate before any reference mapping exists"
        );
        return;
    }
    if let Some(candidate) = numeric_candidate_from_line(line, index) {
        state.numeric_candidates.push(candidate);
    }
}

/// Scans eligible lines, leaving fence contents untouched.
fn collect_scan_updates(lines: &[String], state: &mut DefinitionScanState<'_>) {
    let mut fences = FenceTracker::default();
    for (index, line) in lines.iter().enumerate() {
        let fence = fences.observe_source_line(line);
        if fence.is_fence_marker || fence.is_in_fence {
            continue;
        }
        if !collect_explicit_definition(line, index, state) {
            collect_numeric_candidate(line, index, state);
        }
    }
}

/// Promotes buffered numeric candidates after explicit mappings are known.
fn finalize_numeric_candidates(state: &mut DefinitionScanState<'_>) {
    for candidate in state.numeric_candidates.drain(..) {
        let new_number = assign_new_number(state.mapping, candidate.number, state.next_number);
        let rewritten_rest = rewrite_tokens(&candidate.rest, state.mapping);
        let mut line = String::with_capacity(
            candidate.indent.len() + candidate.whitespace.len() + rewritten_rest.len() + 8,
        );
        line.push_str(&candidate.indent);
        let header = format!("[^{new_number}]:");
        line.push_str(&header);
        line.push_str(&candidate.whitespace);
        line.push_str(&rewritten_rest);
        state.definitions.push(DefinitionLine {
            index: candidate.index,
            new_number,
            line,
        });
    }
}

/// Scans `lines` for footnote definitions and numeric candidates, updating
/// the shared reference `mapping` as numbers are assigned. Returns an error if
/// a generated definition index cannot be marked in the source-line bitmap.
pub(in crate::footnotes::renumber) fn collect_definition_updates(
    lines: &[String],
    mapping: &mut HashMap<usize, usize>,
) -> Result<DefinitionUpdates, DefinitionLineIndexError> {
    let mut next_number = mapping.values().copied().max().unwrap_or(0) + 1;
    let numeric_list_range = footnote_block_range(lines);
    let skip_numeric_conversion = if let Some((start, _)) = numeric_list_range {
        if let Some(has_definitions) = has_existing_footnote_block(lines, start) {
            has_definitions
        } else {
            debug!(
                operation = "collect_definition_updates",
                start,
                lines = lines.len(),
                "numeric-list prefix range unavailable; skipping conversion",
            );
            true
        }
    } else {
        false
    };
    let mut state = DefinitionScanState {
        mapping,
        next_number: &mut next_number,
        numeric_list_range,
        skip_numeric_conversion,
        definitions: Vec::new(),
        numeric_candidates: Vec::new(),
    };
    collect_scan_updates(lines, &mut state);
    finalize_numeric_candidates(&mut state);

    let mut is_definition_line = vec![false; lines.len()];
    for definition in &state.definitions {
        let Some(flag) = is_definition_line.get_mut(definition.index) else {
            return Err(DefinitionLineIndexError {
                index: definition.index,
                lines: lines.len(),
            });
        };
        *flag = true;
    }

    Ok(DefinitionUpdates {
        definitions: state.definitions,
        is_definition_line,
    })
}
