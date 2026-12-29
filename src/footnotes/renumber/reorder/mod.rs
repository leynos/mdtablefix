//! Reordering of footnote-definition blocks for footnote renumbering.
//!
//! The sibling [`definitions`](super::definitions) module owns definition
//! scanning; this module takes the resulting rewrite plan and reorders the
//! definition block so definitions appear in ascending footnote-number order.
//! Splitting the two keeps each source file readable and within the
//! repository size limit.

use std::collections::HashMap;

use super::{
    definitions::{DefinitionLine, definition_segment_end},
    is_definition_continuation,
    parse_definition,
};

/// One reorderable unit: `(new_number, original_index, lines)`.
///
/// `new_number` drives the sort order, `original_index` breaks ties, and
/// `lines` holds the definition header plus any leading and continuation rows
/// that must travel with it.
type DefinitionSegment = (usize, usize, Vec<String>);

/// Collects source rows that begin definitions in the selected block.
///
/// Segment construction depends on these exact headers so continuation rows
/// can move with the definition that owns them.
fn collect_header_positions(lines: &[String], start: usize, end: usize) -> Option<Vec<usize>> {
    let mut positions = Vec::new();
    for index in start..end {
        if parse_definition(lines.get(index)?).is_some() {
            positions.push(index);
        }
    }
    Some(positions)
}

/// Indexes rewrite plans by their original source row within the block.
///
/// Plans outside the selected range are ignored because this pass must not
/// move definitions belonging to another block.
fn build_def_lookup(
    definitions: &[DefinitionLine],
    start: usize,
    end: usize,
) -> HashMap<usize, &DefinitionLine> {
    definitions
        .iter()
        .filter(|definition| (start..end).contains(&definition.index))
        .map(|definition| (definition.index, definition))
        .collect()
}

/// Finds blank prefix rows that should travel with the next definition segment.
///
/// Indented continuation rows are excluded: they belong to the preceding
/// definition even when they contain whitespace.
fn leading_segment_start(lines: &[String], consumed: usize, position: usize) -> Option<usize> {
    let mut leading_start = position;
    while leading_start > consumed {
        let line = lines.get(leading_start.checked_sub(1)?)?;
        if !is_travelling_blank_row(line) {
            break;
        }
        leading_start -= 1;
    }
    Some(leading_start)
}

/// Reports whether a row is blank spacing that belongs to the next segment.
///
/// A blank row before a definition is spacing that should travel with it, but an
/// indented continuation row is part of the preceding definition even when it
/// contains only whitespace, so it must not be absorbed.
fn is_travelling_blank_row(line: &str) -> bool {
    line.trim().is_empty() && !is_definition_continuation(line)
}

/// Builds a definition header together with its prefix and continuation rows.
///
/// The tuple retains the new number and original row so sorting is stable when
/// two definitions resolve to the same number.
fn build_definition_segment(
    lines: &[String],
    definition: &DefinitionLine,
    leading_start: usize,
    position: usize,
    next_bound: usize,
) -> Option<DefinitionSegment> {
    let capacity = next_bound.checked_sub(leading_start)?.max(1);
    let mut segment = Vec::with_capacity(capacity);
    segment.extend(lines.get(leading_start..position)?.iter().cloned());
    segment.push(definition.line.clone());
    let tail_start = position.checked_add(1)?;
    if tail_start < next_bound {
        let tail = lines.get(tail_start..next_bound)?;
        segment.extend(tail.iter().cloned());
    }
    Some((definition.new_number, definition.index, segment))
}

/// Builds all movable definition segments in their original order.
///
/// Rows before the first header become a block prefix and are not attached to
/// any segment, preserving spacing and unrelated content.
fn build_segments(
    lines: &[String],
    header_positions: &[usize],
    def_lookup: &HashMap<usize, &DefinitionLine>,
    start: usize,
    end: usize,
) -> Option<Vec<DefinitionSegment>> {
    let prefix_len = header_positions.first().map_or(0, |first| first - start);
    let mut consumed = start.checked_add(prefix_len)?;
    let mut segments = Vec::new();

    for &position in header_positions {
        let leading_start = leading_segment_start(lines, consumed, position)?;
        let next_bound = definition_segment_end(lines, position, end)?;
        let definition = def_lookup.get(&position)?;
        debug_assert!(
            position >= leading_start,
            "definition header {position} cannot precede leading segment start {leading_start}",
        );
        segments.push(build_definition_segment(
            lines,
            definition,
            leading_start,
            position,
            next_bound,
        )?);
        consumed = next_bound;
    }

    Some(segments)
}

/// Removes leading blank rows from the first segment for boundary restoration.
///
/// Reordering cannot leave those rows before the first definition without
/// changing the block shape, so the caller appends them at the first boundary.
fn migrate_first_leading(segments: &mut [DefinitionSegment]) -> Option<Vec<String>> {
    let (_, _, first_segment) = segments.first_mut()?;
    let first_content = first_segment
        .iter()
        .position(|line| !line.trim().is_empty() || is_definition_continuation(line))?;
    Some(first_segment.drain(..first_content).collect())
}

/// Reassembles a reordered block while preserving its original row count.
///
/// The prefix remains at the front and migrated blank rows are inserted after
/// the first sorted segment to keep block-level spacing stable.
fn compose_reordered_block(
    lines: &[String],
    start: usize,
    prefix_len: usize,
    segments: Vec<DefinitionSegment>,
    mut first_leading: Vec<String>,
) -> Option<Vec<String>> {
    let mut reordered = Vec::new();
    if prefix_len > 0 {
        let prefix_end = start.checked_add(prefix_len)?;
        let prefix = lines.get(start..prefix_end)?;
        reordered.extend(prefix.iter().cloned());
    }

    for (idx, (_, _, segment)) in segments.into_iter().enumerate() {
        reordered.extend(segment);
        if idx == 0 && !first_leading.is_empty() {
            reordered.append(&mut first_leading);
        }
    }

    Some(reordered)
}

/// Applies a reordered block only when its assembled row count is unchanged.
fn apply_reordered_block(
    lines: &mut [String],
    start: usize,
    end: usize,
    reordered: Vec<String>,
) -> Option<()> {
    if reordered.len() != end.checked_sub(start)? {
        return None;
    }
    let block = lines.get_mut(start..end)?;
    for (target, source) in block.iter_mut().zip(reordered) {
        *target = source;
    }
    Some(())
}

/// Reorders the definition block in `lines[start..end]` so its definitions
/// appear in ascending `new_number` order, ties broken by original `index`.
///
/// `definitions` supplies the new numbering. Continuation lines stay
/// attached to their definition, the block prefix (any rows before the
/// first definition) is preserved, and leading blank lines on the first
/// reordered segment are migrated to the boundary between the first and
/// second segments so block-level spacing is not lost. The slice is mutated
/// in place. Returns `None` when a range or assembled segment is invalid,
/// `Some(false)` when no reorder is needed, and `Some(true)` after a reorder.
pub(super) fn reorder_definition_block(
    lines: &mut [String],
    start: usize,
    end: usize,
    definitions: &[DefinitionLine],
) -> Option<bool> {
    if start > end || end > lines.len() {
        return None;
    }
    let header_positions = collect_header_positions(lines, start, end)?;
    if header_positions.len() <= 1 {
        return Some(false);
    }

    let def_lookup = build_def_lookup(definitions, start, end);
    if def_lookup.len() <= 1 {
        return Some(false);
    }

    let prefix_len = header_positions.first().map_or(0, |first| first - start);
    let mut segments = build_segments(lines, &header_positions, &def_lookup, start, end)?;
    if segments.len() <= 1 {
        return Some(false);
    }

    segments.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
    let first_leading = migrate_first_leading(&mut segments)?;
    let reordered = compose_reordered_block(lines, start, prefix_len, segments, first_leading)?;
    apply_reordered_block(lines, start, end, reordered)?;
    Some(true)
}

#[cfg(test)]
mod tests;
