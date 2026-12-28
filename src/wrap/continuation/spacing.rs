//! Join spacing and width-triggered verbatim decisions for continuations.
//!
//! Joining a soft-wrapped chunk onto a pending buffer is not simple
//! concatenation. A space may have to be synthesised so two prose words do not
//! fuse, and that space must be suppressed when the chunk begins with the
//! closing fence of the open span or when Markdown's join space would become
//! code payload. Separately, a chunk that closes the open span may prove that
//! reflowing the buffer would exceed its protected width, in which case the
//! source lines are emitted verbatim instead.
//!
//! Both decisions are queries over the pending buffer and the chunk, so they
//! live here rather than in the join-and-dispatch path in [`super`]. Nothing in
//! this module mutates the pending buffer or writes output.

use tracing::trace;

use super::super::{
    paragraph::{ContinuationMode, ParagraphState, PendingPrefix},
    tokenize::{self, parse_open_code_span, position_after_close, scan_continuation_span_state},
    width,
};

/// Decide whether wrapping a continuation would exceed its protected width.
///
/// A verbatim flush preserves source text when an open code span cannot be
/// safely reflowed without changing its displayed content or prefix alignment.
pub(super) fn should_emit_verbatim_for_width(
    text: &str,
    state: &ParagraphState,
    mut measure: impl FnMut(&[&str]) -> usize,
) -> bool {
    if text.is_empty() {
        trace!(
            emit = false,
            reason = "empty_text",
            "checked width-triggered verbatim continuation"
        );
        return false;
    }

    let Some(pending) = state.pending_prefix.as_ref() else {
        trace!(
            emit = false,
            reason = "no_pending_prefix",
            "checked width-triggered verbatim continuation"
        );
        return false;
    };

    let open_fence_len = pending.open_fence_len.unwrap_or(0);
    let closes_pending_span_at_end = position_after_close(text, 0, open_fence_len)
        .is_some_and(|close_end| text[close_end..].trim().is_empty())
        && matches!(
            scan_continuation_span_state(text, open_fence_len),
            None | Some(0)
        );

    if !closes_pending_span_at_end {
        trace!(
            emit = false,
            closes_pending_span_at_end,
            open_fence_len,
            "checked width-triggered verbatim continuation"
        );
        return false;
    }

    let separator = if join_needs_space(pending, text) {
        " "
    } else {
        ""
    };
    let projected_width = measure(&[pending.rest.as_str(), separator, text]);
    let emit = !width::fits(projected_width, pending.rest_width);
    trace!(
        emit,
        ?pending.continuation_mode,
        projected_width,
        rest_width = pending.rest_width,
        closes_pending_span_at_end,
        open_fence_len,
        "checked width-triggered verbatim continuation"
    );
    emit
}

/// Projection and emission must agree on the synthetic separator.
/// A closing backtick or a tight code span suppresses it.
pub(super) fn join_needs_space(pending: &PendingPrefix, text: &str) -> bool {
    if pending.rest.is_empty() || pending.continuation_mode == ContinuationMode::TightCodeSpan {
        return false;
    }
    let open = pending.open_fence_len.unwrap_or(0);
    let leading = tokenize::opening_fence_run_len(text.as_bytes(), text);
    leading != Some(open) && !suppresses_join_space_after_nested_open_paren(&pending.rest, open)
}

/// Join a soft-wrapped continuation onto pending prefixed text.
///
/// Never synthesizes closing fences. Only backticks present in the source may
/// close an open span. The caller derives `needs_space` from the leading fence
/// run, the continuation mode, and the nested-parenthesis guard. A space is
/// inserted only when `existing` is non-empty and `needs_space` is true; an
/// empty continuation is a no-op that returns `false`.
pub(super) fn join_pending_continuation(
    existing: &mut String,
    continuation: &str,
    needs_space: bool,
) -> bool {
    if continuation.is_empty() {
        return false;
    }

    if !existing.is_empty() && needs_space {
        existing.push(' ');
    }
    existing.push_str(continuation);

    true
}

/// Reports whether a join space must be suppressed because the open code span
/// ends on a nested, still-unclosed `(`.
///
/// Normally a soft-wrapped continuation is joined with a single space, but that
/// space is wrong when the pending text ends mid-token inside a code span — for
/// example a Rust path such as `foo((bar` split after the inner `(`. The guard
/// only fires when a span is actually open (`open_fence_len > 0`) and `existing`
/// ends with `(`, and only when the parenthesis nesting inside the span is
/// deeper than one: a single open paren is an ordinary word boundary that
/// should still take the space, whereas depth `> 1` signals a nested construct
/// whose halves must abut. See [`unclosed_parenthesis_depth`] for the depth
/// count.
fn suppresses_join_space_after_nested_open_paren(existing: &str, open_fence_len: usize) -> bool {
    if open_fence_len == 0 || !existing.ends_with('(') {
        return false;
    }

    let Some((_, code_tail)) = parse_open_code_span(existing) else {
        return false;
    };

    unclosed_parenthesis_depth(code_tail) > 1
}

/// Counts the net depth of unclosed `(` runs left open by `text`.
///
/// The running count saturates at zero on each `)`, so a closer never
/// underflows the `usize`; a later `(` raises it again, so `))(` reports
/// depth `1` rather than `0`. This tolerance is deliberate: the caller only
/// cares whether nesting is deeper than one, and code spans may legitimately
/// carry unbalanced parentheses that must not abort the join-space heuristic in
/// [`suppresses_join_space_after_nested_open_paren`].
fn unclosed_parenthesis_depth(text: &str) -> usize {
    text.chars().fold(0usize, |depth, ch| match ch {
        '(' => depth.saturating_add(1),
        ')' => depth.saturating_sub(1),
        _ => depth,
    })
}
