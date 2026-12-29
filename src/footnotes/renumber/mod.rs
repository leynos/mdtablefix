//! Sequential renumbering of footnote references and definitions.

use std::{collections::HashMap, sync::LazyLock};

use regex::{Captures, Match, Regex};

/// Footnote definition parsing and scanning.
mod definitions;
/// Footnote-definition block reordering.
mod reorder;
mod parsing {
    //! Internal alias for the parent module's definition parts.

    pub(super) use super::super::parsing::DefinitionParts;
}

#[cfg(test)]
use definitions::numeric_candidate_from_line;
use definitions::{
    DefinitionUpdates,
    collect_definition_updates,
    rewrite_definition_headers,
    settled_definitions,
};
use reorder::reorder_definition_block;
use tracing::debug;

use super::{
    lists::{footnote_block_range, has_existing_footnote_block, trimmed_range},
    parsing::{FOOTNOTE_LINE_RE, is_definition_continuation, parse_definition},
    strip_blockquote_markers,
};
use crate::{
    textproc::{Token, push_original_token, tokenize_markdown},
    wrap::{FenceObservation, FenceTracker},
};

/// Finds numeric GFM references that may need sequential renumbering.
///
/// Definition headers use the same shape, so callers must run the match
/// through [`is_definition_like`] before treating it as prose.
static FOOTNOTE_REF_RE: LazyLock<Regex> = lazy_regex!(
    r"\[\^(?P<num>\d+)\]",
    "footnote reference pattern should compile",
);

/// Checks that text before a reference contains only definition prefixes.
///
/// Whitespace and blockquote markers are valid before a definition header;
/// other prose means the matching reference is ordinary document content.
fn matches_definition_prefix(prefix: &str) -> bool { strip_blockquote_markers(prefix).is_empty() }

/// Determines whether a reference-shaped match is part of a definition header.
///
/// This guard prevents renumbering the identifier in `[^n]:` before the
/// definition rewrite has applied the shared mapping.
fn is_definition_like(text: &str, mat: &Match) -> Option<bool> {
    let prefix = text.get(..mat.start())?;
    if !matches_definition_prefix(prefix) {
        return Some(false);
    }
    let suffix = text.get(mat.end()..)?;
    let trimmed = suffix.trim_start_matches(char::is_whitespace);
    if !trimmed.starts_with(':') {
        return Some(false);
    }
    if suffix.len() == trimmed.len() && trimmed.starts_with("::") {
        return Some(false);
    }
    Some(parse_definition(text.trim_end()).is_some())
}

/// Rewrites one reference match, or reports an unavailable required capture.
fn rewrite_reference_match(
    text: &str,
    caps: &Captures<'_>,
    mapping: &HashMap<usize, usize>,
) -> Option<String> {
    let matched = caps.get(0)?;
    if is_definition_like(text, &matched)? {
        return Some(matched.as_str().to_owned());
    }
    let number = caps.name("num")?.as_str().parse::<usize>().ok();
    Some(
        number
            .and_then(|number| mapping.get(&number).copied())
            .map_or_else(
                || matched.as_str().to_owned(),
                |new_number| format!("[^{new_number}]"),
            ),
    )
}

/// Rewrites prose references in one token text segment using `mapping`.
///
/// Definition-shaped matches are retained so headers and their bodies can be
/// rewritten as a unit by the definition scanner. Returns `None` if a match
/// lacks a required capture or byte boundary, allowing the caller to retain
/// the whole original segment.
fn rewrite_refs_in_segment(text: &str, mapping: &HashMap<usize, usize>) -> Option<String> {
    let mut missing_capture = false;
    let rewritten = FOOTNOTE_REF_RE
        .replace_all(text, |caps: &Captures| {
            rewrite_reference_match(text, caps, mapping).unwrap_or_else(|| {
                missing_capture = true;
                caps.get(0)
                    .map_or_else(String::new, |mat| mat.as_str().to_owned())
            })
        })
        .into_owned();
    (!missing_capture).then_some(rewritten)
}

/// Rewrites references in text tokens while preserving non-text Markdown.
///
/// Code and other protected tokens are copied byte-for-byte so a footnote-like
/// string inside them remains literal content.
fn rewrite_tokens(text: &str, mapping: &HashMap<usize, usize>) -> String {
    let mut rewritten = String::with_capacity(text.len());
    let mut missing_capture = false;
    for token in tokenize_markdown(text) {
        match token {
            Token::Text(segment) => {
                if let Some(replacement) = rewrite_refs_in_segment(segment, mapping) {
                    rewritten.push_str(&replacement);
                } else {
                    missing_capture = true;
                    rewritten.push_str(segment);
                }
            }
            other => push_original_token(&other, &mut rewritten),
        }
    }
    if missing_capture {
        debug!(
            operation = "rewrite_tokens",
            "one or more footnote text segments were preserved because a capture or range was \
             unavailable",
        );
    }
    rewritten
}

/// Collect first-seen reference numbers from prose outside fenced blocks.
///
/// For example, a reference after a matching outer fence closer is eligible,
/// while a reference between the opener and closer remains literal.
fn collect_reference_mapping(lines: &[String]) -> HashMap<usize, usize> {
    let mut mapping = HashMap::new();
    let mut next = 1;
    let mut fences = FenceTracker::default();
    let mut missing_capture = false;
    for line in lines {
        let fence = fences.observe_source_line(line);
        if fence.is_fence_marker || fence.is_in_fence {
            continue;
        }
        for token in tokenize_markdown(line) {
            if let Token::Text(text) = token {
                missing_capture |=
                    collect_reference_mapping_from_text(text, &mut mapping, &mut next).is_none();
            }
        }
    }
    if missing_capture {
        debug!(
            operation = "collect_reference_mapping",
            "one or more footnote matches lacked a required capture or byte boundary",
        );
    }
    mapping
}

/// Adds first-seen references from a text segment to the shared mapping.
///
/// Definition headers are excluded because their numbers describe definitions,
/// not the document order in which references are encountered. Returns `None`
/// when a match has a missing capture or unavailable byte boundary.
fn collect_reference_mapping_from_text(
    text: &str,
    mapping: &mut HashMap<usize, usize>,
    next: &mut usize,
) -> Option<()> {
    let mut missing_capture = false;
    for caps in FOOTNOTE_REF_RE.captures_iter(text) {
        let Some(mat) = caps.get(0) else {
            missing_capture = true;
            continue;
        };
        match is_definition_like(text, &mat) {
            Some(true) => continue,
            Some(false) => {}
            None => {
                missing_capture = true;
                continue;
            }
        }
        let Some(number_capture) = caps.name("num") else {
            missing_capture = true;
            continue;
        };
        let Ok(number) = number_capture.as_str().parse::<usize>() else {
            continue;
        };
        if mapping.contains_key(&number) {
            continue;
        }
        mapping.insert(number, *next);
        *next += 1;
    }
    (!missing_capture).then_some(())
}

/// Locates the trailing contiguous block containing footnote definitions.
///
/// Continuation and blank lines stay with the block, while unrelated trailing
/// prose prevents reordering a partial or non-footnote suffix.
fn footnote_definition_block_range(lines: &[String]) -> Option<(usize, usize)> {
    let (start, end) = trimmed_range(lines, |line| {
        line.trim().is_empty()
            || parse_definition(line).is_some()
            || is_definition_continuation(line)
    });
    let block = lines.get(start..end)?;
    let leading = block
        .iter()
        .take_while(|line| is_non_definition_prefix_line(line))
        .count();
    block
        .iter()
        .skip(leading)
        .any(|line| parse_definition(line).is_some())
        .then_some((start + leading, end))
}

/// Reports whether a line can be skipped before a definition block starts.
///
/// A blank line is spacing rather than a definition, and a line that is not a
/// definition cannot begin the block, so both are skipped while the start cursor
/// advances to the first definition.
fn is_non_definition_prefix_line(line: &str) -> bool {
    parse_definition(line).is_none() && !line.trim().is_empty()
}

/// Reports whether a fence or definition line must remain unchanged.
fn is_literal_or_definition(fence: FenceObservation, is_definition_line: bool) -> bool {
    fence.is_fence_marker || fence.is_in_fence || is_definition_line
}

/// Outcome of applying reference mappings to source lines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MappingApplication {
    /// The line slice and definition bitmap had matching lengths.
    Applied,
    /// Rewriting proceeded despite a mismatched definition bitmap.
    AppliedWithBitmapMismatch {
        /// Number of source lines being rewritten.
        lines: usize,
        /// Number of definition flags available.
        flags: usize,
    },
}

/// Rewrite eligible prose references while preserving definitions and fences.
///
/// For example, a reference after a blockquote fence ends is rewritten, while
/// a reference within that fence remains unchanged. Returns the bitmap
/// alignment outcome for the operation boundary to report.
fn apply_mapping_to_lines(
    lines: &mut [String],
    mapping: &HashMap<usize, usize>,
    is_definition_line: &[bool],
) -> MappingApplication {
    let bitmap_matches = is_definition_line.len() == lines.len();
    let mut fences = FenceTracker::default();
    for (idx, line) in lines.iter_mut().enumerate() {
        let fence = fences.observe_source_line(line);
        let is_definition = match is_definition_line.get(idx) {
            Some(flag) => *flag,
            None => false,
        };
        if is_literal_or_definition(fence, is_definition) {
            continue;
        }
        *line = rewrite_tokens(line, mapping);
    }
    if bitmap_matches {
        MappingApplication::Applied
    } else {
        MappingApplication::AppliedWithBitmapMismatch {
            lines: lines.len(),
            flags: is_definition_line.len(),
        }
    }
}

/// Plans the renumbering of `lines`: the reference mapping and the definitions.
///
/// Returns [`None`] when there is nothing to renumber: a document with neither
/// references nor definition updates, or one where no definition updates were
/// collected while a numeric-list line matching `FOOTNOTE_LINE_RE` remains, so
/// the references pointing at that list are left alone.
fn plan_renumbering(lines: &[String]) -> Option<(HashMap<usize, usize>, DefinitionUpdates)> {
    let mut mapping = collect_reference_mapping(lines);
    let definitions = match collect_definition_updates(lines, &mut mapping) {
        Ok(definitions) => definitions,
        Err(error) => {
            debug!(
                operation = "plan_renumbering",
                definition_index = error.index,
                lines = error.lines,
                "definition scan produced an unavailable source row",
            );
            return None;
        }
    };

    if mapping.is_empty() && definitions.definitions.is_empty() {
        return None;
    }

    if definitions.definitions.is_empty()
        && lines.iter().any(|line| FOOTNOTE_LINE_RE.is_match(line))
    {
        return None;
    }

    Some((mapping, definitions))
}

/// Rewrites mapped references and definition headers while keeping fenced
/// content literal and promoting matching trailing list items when eligible.
pub(super) fn renumber_labels(lines: &mut [String]) {
    if let Some((mapping, definitions)) = plan_renumbering(lines) {
        if let MappingApplication::AppliedWithBitmapMismatch { lines, flags } =
            apply_mapping_to_lines(lines, &mapping, &definitions.is_definition_line)
        {
            debug!(
                operation = "renumber_labels",
                lines,
                definition_flags = flags,
                "definition bitmap does not align with source lines; available flags were applied",
            );
        }
        if rewrite_definition_headers(lines, &definitions.definitions).is_err() {
            debug!(
                operation = "renumber_labels",
                lines = lines.len(),
                definitions = definitions.definitions.len(),
                "definition rewrite plan contains an unavailable source row",
            );
        }
        debug!(
            references = mapping.len(),
            definitions = definitions.definitions.len(),
            "renumbering footnote references and definition headers"
        );
    }
}

/// Reorders the definition block of a document whose labels are already final.
///
/// This is the structural half of [`renumber_labels`]: it leaves every number
/// as it stands and only sorts the block, so definitions appear in ascending
/// number order with their continuation lines attached. The numbers are
/// [`renumber_labels`]'s work — it applies the reference mapping to the headers
/// as well as the references — and numbering the headers again here would take
/// fresh numbers from the free pool for the definitions no reference points at,
/// in line order, which moves a definition the label stage had placed ahead of
/// another behind it.
///
/// Lines inside fenced code blocks are never treated as headers.
pub(super) fn reorder_footnotes(lines: &mut [String]) {
    let Some((start, end)) = footnote_definition_block_range(lines) else {
        return;
    };

    let definitions = settled_definitions(lines);

    if reorder_definition_block(lines, start, end, &definitions).is_none() {
        debug!(
            operation = "reorder_footnotes",
            start,
            end,
            lines = lines.len(),
            "definition reorder could not be applied because a range or segment was unavailable",
        );
        return;
    }

    debug!(
        start,
        end,
        definitions = definitions.len(),
        "reordering the footnote definition block"
    );
}

#[cfg(test)]
mod tests;
