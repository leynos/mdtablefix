//! Line fitting for inline wrapping.
//!
//! This module turns the grouped token spans produced by `span_grouping` into
//! rendered `InlineFragment`s, fits them with `textwrap`, and renders the
//! result back into Markdown lines that keep code spans, links, and footnote
//! references atomic.

use std::ops::Range;

use textwrap::wrap_algorithms::wrap_first_fit;

use super::{
    fragment::{InlineFragment, width_as_f64},
    normalize::normalize_footnote_ref_spacing,
    postprocess::{line_width, merge_whitespace_only_lines, rebalance_atomic_tails},
    predicates::is_whitespace_token,
    span_grouping::determine_token_span_observed,
    touching::join_touching_fragments,
};
use crate::wrap::{
    observer::{FragmentKind, ObserverHandle},
    tokenize,
    width,
};

/// Returns whether `token` is sentence punctuation to glue onto a code span.
fn glues_to_code_span(token: &str) -> bool { token.len() == 1 && ".?!,:;".contains(token) }

/// Appends the token span into the rendered fragment buffer `text`.
///
/// `tokens` supplies the source tokens and `span` identifies the grouped range
/// to copy. This helper mutates `text` in place and preserves the invariant
/// that punctuation after code spans keeps its original Markdown spacing.
fn push_span_text(text: &mut String, tokens: &[String], span: Range<usize>) {
    for token in &tokens[span] {
        if glues_to_code_span(token) && text.trim_end().ends_with('`') {
            text.truncate(text.trim_end_matches(char::is_whitespace).len());
        }
        text.push_str(token);
    }
}

/// Builds Markdown-aware fragments from the segmented token stream `tokens`.
///
/// The return value preserves token order while grouping inline code, links,
/// and whitespace runs into `InlineFragment` values with precomputed widths.
/// This helper never panics when `tokens` is well-formed.
fn build_fragments(tokens: &[String], observer: &mut ObserverHandle<'_>) -> Vec<InlineFragment> {
    let mut fragments: Vec<InlineFragment> = Vec::new();
    let mut i = 0;

    while i < tokens.len() {
        let (group_end, _group_width) = determine_token_span_observed(tokens, i, observer);
        let span = i..group_end;
        let text = if tokens[i..group_end]
            .iter()
            .all(|token| is_whitespace_token(token))
        {
            tokens[span].join("")
        } else {
            let mut text = String::new();
            push_span_text(&mut text, tokens, span);
            text
        };
        fragments.push(InlineFragment::new_observed(text, observer));
        i = group_end;
    }

    join_touching_fragments(fragments, observer)
}

/// Returns whether `line` contains one link fragment.
fn is_single_link_line(line: &[InlineFragment]) -> bool {
    line.len() == 1 && line[0].kind == FragmentKind::Link
}

/// Returns whether `fragment` reads as ordinary prose after a boundary link.
fn is_prose(fragment: &InlineFragment) -> bool { fragment.is_whitespace() || fragment.is_plain() }

/// Returns whether `line` begins with a link followed by prose.
fn starts_with_boundary_link(line: &[InlineFragment]) -> bool {
    line.first()
        .is_some_and(|fragment| fragment.kind == FragmentKind::Link)
        && line.get(1).is_some_and(is_prose)
}

/// Splits a link first fragment from trailing prose after a boundary wrap.
fn split_boundary_link_line(
    previous_line: &[InlineFragment],
    line: &[InlineFragment],
    width: usize,
) -> Option<(Vec<InlineFragment>, Vec<InlineFragment>)> {
    if !width::near_full(line_width(previous_line), width) || !starts_with_boundary_link(line) {
        return None;
    }

    Some((vec![line[0].clone()], line[1..].to_vec()))
}

/// Returns whether a boundary link fragment should be finalized now.
fn should_flush_boundary_link(
    lines: &[String],
    buffer: &[InlineFragment],
    next: &InlineFragment,
    width: usize,
) -> bool {
    is_single_link_line(buffer)
        && is_prose(next)
        && lines
            .last()
            .is_some_and(|line| width::near_full(width::measure(line), width))
}

/// Renders one wrapped fragment line back into Markdown text.
///
/// `line` supplies the fragments to render. `is_final_output_line` determines
/// whether a single trailing space may be trimmed. When
/// `strip_leading_carry_whitespace` is set, carry whitespace from the wrap
/// pipeline is removed from continuation lines only. The return value is the
/// emitted text for that line, and this helper preserves the invariant that
/// hard-break double spaces survive on the final output line.
fn render_line(
    line: &[InlineFragment],
    is_final_output_line: bool,
    strip_leading_carry_whitespace: bool,
) -> String {
    let mut text = line
        .iter()
        .map(|fragment| fragment.text.as_str())
        .collect::<String>();

    // A break the wrapper made must render as a soft break, so every trailing
    // space goes: two or more left at a line end would read as a hard break.
    // Only the final line keeps them, since there they are the source's own.
    if !is_final_output_line {
        text.truncate(text.trim_end_matches(' ').len());
    }

    if strip_leading_carry_whitespace {
        text = text.trim_start().to_string();
    }

    text
}

/// Groups the buffered fragments into lines no wider than `width`.
fn wrap_buffer(buffer: &[InlineFragment], width: usize) -> Vec<Vec<InlineFragment>> {
    let wrapped = wrap_first_fit(buffer, &[width_as_f64(width)]);
    let raw_lines = wrapped.iter().map(|line| line.to_vec()).collect::<Vec<_>>();
    let mut grouped_lines = merge_whitespace_only_lines(&raw_lines, width);
    rebalance_atomic_tails(&mut grouped_lines, width);
    grouped_lines
}

/// Splits a boundary link line from its trailing prose and flushes both.
///
/// Returns whether the boundary split applied. A layout with fewer than two
/// lines has no penultimate line to compare against, so the split is declined
/// rather than indexed past the start of the slice.
fn flush_boundary_link(
    grouped_lines: &[Vec<InlineFragment>],
    width: usize,
    lines: &mut Vec<String>,
    buffer: &mut Vec<InlineFragment>,
) -> bool {
    let split = grouped_lines
        .len()
        .checked_sub(2)
        .and_then(|penultimate| grouped_lines.get(penultimate))
        .zip(grouped_lines.last())
        .and_then(|(previous, line)| split_boundary_link_line(previous, line, width));
    let Some((link_line, remaining_line)) = split else {
        return false;
    };

    for line in &grouped_lines[..grouped_lines.len() - 1] {
        lines.push(render_line(line, false, !lines.is_empty()));
    }
    lines.push(render_line(&link_line, false, !lines.is_empty()));
    *buffer = remaining_line;
    true
}

/// Renders every grouped line except the last into `lines`.
fn flush_all_but_last(grouped_lines: &mut [Vec<InlineFragment>], lines: &mut Vec<String>) {
    for line in &grouped_lines[..grouped_lines.len() - 1] {
        lines.push(render_line(line, false, !lines.is_empty()));
    }
}

/// Retain a line until a new fragment could force a break.
///
/// Fragment widths already include all spaces and there are no break
/// penalties. While their sum fits, first-fit can only return one line and
/// neither postprocessor can move text across a line boundary. For example,
/// three one-column fragments at width three need no layout call.
fn fit_fragments(
    fragments: Vec<InlineFragment>,
    width: usize,
    mut layout: impl FnMut(&[InlineFragment], usize) -> Vec<Vec<InlineFragment>>,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut buffer = Vec::new();
    let mut columns = 0_usize;
    let limit = width.min(u32::MAX as usize);
    for fragment in fragments {
        if should_flush_boundary_link(&lines, &buffer, &fragment, width) {
            lines.push(render_line(&buffer, false, !lines.is_empty()));
            buffer.clear();
            columns = 0;
            if fragment.is_whitespace() {
                continue;
            }
        }

        columns = width::extend(columns, fragment.width);
        buffer.push(fragment);
        if width::fits(columns, limit) {
            continue;
        }

        let mut grouped = layout(&buffer, width);
        if grouped.len() <= 1 {
            continue;
        }
        if !flush_boundary_link(&grouped, width, &mut lines, &mut buffer) {
            flush_all_but_last(&mut grouped, &mut lines);
            buffer = grouped.pop().unwrap_or_default();
        }
        // Rebalancing may have moved an atomic tail into the retained line.
        columns = line_width(&buffer);
    }
    if !buffer.is_empty() {
        lines.push(render_line(&buffer, true, !lines.is_empty()));
    }
    lines
}

/// Wraps inline Markdown `text` while reporting classification events to
/// `observer`.
///
/// This is the observer-threaded form of [`wrap_preserving_code`]; wrapping
/// behaviour and the meaning of `width` are identical, and it never panics for
/// valid input. Events are emitted only while `observer` is `Some`; passing
/// `None` runs the pure domain path and emits nothing.
///
/// Events carry borrowed data only. Deriving anything costlier than a copy —
/// Unicode length counts, for example — is the observer's responsibility, so an
/// adapter that gates on a disabled log level performs no per-event work.
/// Observers must record content-free metadata only and never the token text
/// itself.
pub(in crate::wrap) fn wrap_preserving_code_observed(
    text: &str,
    width: usize,
    observer: &mut ObserverHandle<'_>,
) -> Vec<String> {
    let tokens = tokenize::segment_inline_observed(text, observer);
    if tokens.is_empty() {
        return Vec::new();
    }

    let tokens = normalize_footnote_ref_spacing(&tokens);
    let fragments = build_fragments(&tokens, observer);
    fit_fragments(fragments, width, wrap_buffer)
}

#[cfg(test)]
mod tests {
    //! Bound the layout work independently of machine speed.

    use rstest::rstest;

    use super::{InlineFragment, fit_fragments, wrap_buffer};

    #[rstest]
    #[case(128)]
    #[case(8192)]
    fn a_fitting_paragraph_does_not_refit_prefixes(#[case] words: usize) {
        let input = "界 ".repeat(words);
        let fragments = input
            .chars()
            .map(|ch| InlineFragment::new(ch.to_string()))
            .collect();
        let mut visited = 0;
        let lines = fit_fragments(fragments, words * 3, |buffer, width| {
            visited += buffer.len();
            wrap_buffer(buffer, width)
        });
        assert_eq!(
            lines,
            [input],
            "the exact-width paragraph should remain intact"
        );
        assert_eq!(visited, 0, "a fitting line should require no prefix layout");
    }

    #[test]
    fn overflow_reuses_the_retained_line_width() {
        let fragments = ["界", " ", "界", " ", "界"]
            .into_iter()
            .map(|text| InlineFragment::new(text.to_owned()))
            .collect();
        let mut visited = 0;
        let lines = fit_fragments(fragments, 3, |buffer, width| {
            visited += buffer.len();
            wrap_buffer(buffer, width)
        });
        assert_eq!(
            lines,
            ["界", "界", "界"],
            "a wide glyph must not fit in one column"
        );
        assert_eq!(
            visited, 6,
            "only the two overflowing prefixes should reach layout"
        );
    }
}

#[cfg(test)]
#[path = "width_tests.rs"]
mod width_tests;
