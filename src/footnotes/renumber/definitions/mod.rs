//! Definition scanning helpers for footnote renumbering.
//!
//! This module owns rewrite-plan data and the shared definition-segment
//! boundary. Its [`scan`] child constructs rewrite plans, while the sibling
//! [`reorder`](super::reorder) module orders their blocks.

use super::{is_definition_continuation, parse_definition};
use crate::wrap::FenceTracker;

mod scan;
pub(super) use scan::collect_definition_updates;
#[cfg(test)]
pub(super) use scan::numeric_candidate_from_line;

/// Rewrite plan for a single footnote-definition line.
///
/// Each instance describes one definition that should replace the source
/// line at `index` once renumbering completes. Fields are populated once at
/// construction; the parent module treats the value as read-only state.
#[derive(Clone)]
pub(super) struct DefinitionLine {
    /// Zero-based row of the definition within the original `lines` slice.
    pub(super) index: usize,
    /// New sequential footnote number assigned to this definition.
    pub(super) new_number: usize,
    /// Fully rewritten line, including any leading indent and prefix, ready
    /// to be stored back into `lines[index]`.
    pub(super) line: String,
}

/// A rewrite plan refers to a source row outside the original line slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct DefinitionLineIndexError {
    /// Zero-based row requested by the rewrite plan.
    pub(super) index: usize,
    /// Number of source rows available to the plan.
    pub(super) lines: usize,
}

/// Buffered numeric-list line that may become a footnote definition.
///
/// Candidates are collected on the first pass and finalized once the scan has
/// found every definition, so they take the numbers left over after the
/// explicit `[^n]:` definitions have claimed theirs. All fields are populated
/// at construction and not mutated afterwards.
pub(super) struct NumericCandidate {
    /// Zero-based row in the original `lines` slice.
    index: usize,
    /// Original ordered-list number to renumber.
    number: usize,
    /// Indentation preserved from the source line.
    indent: String,
    /// Whitespace separating the ordered-list marker from the body.
    whitespace: String,
    /// Definition body, still containing any inline `[^n]` references that
    /// will be rewritten using the final mapping.
    rest: String,
}

/// Aggregated output of a single definition scan.
///
/// Returned by [`collect_definition_updates`]. Treat both fields as a
/// matched pair: `is_definition_line` is indexed by source row and
/// `definitions` is keyed by `DefinitionLine::index`.
pub(super) struct DefinitionUpdates {
    /// Rewrite plans for every definition encountered. Explicit `[^n]:`
    /// definitions appear in scan order, and promoted numeric candidates
    /// follow them, also in scan order, as `finalize_numeric_candidates`
    /// appends them once the scan is done.
    pub(super) definitions: Vec<DefinitionLine>,
    /// `is_definition_line[i]` is `true` when row `i` of the source slice is
    /// the header of a footnote definition (existing or freshly promoted),
    /// so the caller can skip reference rewriting on that line.
    pub(super) is_definition_line: Vec<bool>,
}

/// Returns the exclusive end row of the definition segment that begins at
/// `start`, scanning no further than `block_end`.
///
/// A segment absorbs continuation lines and blank lines that merely separate
/// wrapped continuation text, but stops at the next `[^n]:` definition header
/// or any other non-continuation content. Shared with the sibling
/// [`reorder`](super::reorder) module so segment boundaries are computed
/// identically during scanning and reordering. Returns `None` when the supplied
/// range or a derived source row is unavailable.
pub(super) fn definition_segment_end(
    lines: &[String],
    start: usize,
    block_end: usize,
) -> Option<usize> {
    if start >= block_end || block_end > lines.len() {
        return None;
    }
    let mut idx = start.checked_add(1)?;
    while idx < block_end && should_absorb_segment_row(lines, idx, block_end)? {
        idx = idx.checked_add(1)?;
    }
    Some(idx)
}

/// Checks whether a row belongs to the current definition's continuation.
fn should_absorb_segment_row(lines: &[String], index: usize, block_end: usize) -> Option<bool> {
    let line = lines.get(index)?;
    if parse_definition(line).is_some() {
        return Some(false);
    }
    if is_definition_continuation(line) {
        return Some(true);
    }
    Some(line.trim().is_empty() && blank_row_connects_segment(lines, index, block_end)?)
}

/// Reports whether a blank row separates continuation text from a new header.
fn blank_row_connects_segment(lines: &[String], index: usize, block_end: usize) -> Option<bool> {
    let next_index = index.checked_add(1)?;
    if next_index >= block_end {
        return Some(true);
    }
    Some(parse_definition(lines.get(next_index)?).is_none())
}

/// Collects the definition headers of a document whose labels are already
/// final.
///
/// [`renumber_labels`](super::renumber_labels) applies the reference mapping to
/// the headers as well as the references, so each header already carries the
/// number it keeps and only the block's order is left to settle. Numbering the
/// headers from the free pool here would move every definition no reference
/// points at, because those are the ones the pool reaches, and it would do so
/// in line order: a definition the label stage had placed ahead of another
/// would come out behind it.
pub(super) fn settled_definitions(lines: &[String]) -> Vec<DefinitionLine> {
    let mut definitions = Vec::new();
    let mut fences = FenceTracker::default();

    for (index, line) in lines.iter().enumerate() {
        let fence = fences.observe_source_line(line);
        if fence.is_fence_marker || fence.is_in_fence {
            continue;
        }
        if let Some(parts) = parse_definition(line) {
            definitions.push(DefinitionLine {
                index,
                new_number: parts.number,
                line: line.clone(),
            });
        }
    }

    definitions
}

/// Applies the rewrite plan in `definitions` to `lines`, replacing each
/// `lines[definition.index]` with `definition.line`. Other rows are left
/// untouched. Returns an error before mutation if any source row is unavailable.
pub(super) fn rewrite_definition_headers(
    lines: &mut [String],
    definitions: &[DefinitionLine],
) -> Result<(), DefinitionLineIndexError> {
    let line_count = lines.len();
    for definition in definitions {
        if lines.get(definition.index).is_none() {
            return Err(DefinitionLineIndexError {
                index: definition.index,
                lines: line_count,
            });
        }
    }
    for definition in definitions {
        let line = lines
            .get_mut(definition.index)
            .ok_or(DefinitionLineIndexError {
                index: definition.index,
                lines: line_count,
            })?;
        line.clone_from(&definition.line);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
