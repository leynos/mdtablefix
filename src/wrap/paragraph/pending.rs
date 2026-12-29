//! State carried while a prefixed inline-code span crosses source lines.
//!
//! The types and prefix helpers here are owned by paragraph continuation
//! handling. Callers outside `wrap` must use `wrap_text` rather than composing
//! this internal state directly.

use super::{ParagraphState, ParagraphWriter, PrefixLine};
use crate::wrap::width;

/// Buffers a prefixed line whose inline code span continues on later source lines.
pub(in crate::wrap) struct PendingPrefix {
    /// Stores the bullet, blockquote, or footnote prefix.
    pub(in crate::wrap) prefix: String,
    /// Stores joined content after the prefix.
    pub(in crate::wrap) rest: String,
    /// Stores source lines for ambiguous verbatim fallbacks.
    pub(in crate::wrap) original_lines: Vec<String>,
    /// Records byte offsets of spaces inserted across source lines.
    pub(in crate::wrap) synthetic_join_spaces: Vec<usize>,
    /// Stores the display width available after the prefix.
    pub(in crate::wrap) rest_width: usize,
    /// Marks blockquotes whose full prefix repeats on continuations.
    pub(in crate::wrap) repeat_prefix: bool,
    /// Stores the blockquote portion repeated before an indented inner prefix.
    pub(in crate::wrap) outer_prefix: Option<String>,
    /// Marks a closing continuation with a Markdown hard break.
    pub(in crate::wrap) hard_break: bool,
    /// Stores the active inline-code fence length.
    pub(in crate::wrap) open_fence_len: Option<usize>,
    /// Unclosed parenthesis depth in the active code span, updated per chunk.
    pub(in crate::wrap) code_parentheses: usize,
    /// Controls normalization versus verbatim fallback.
    pub(in crate::wrap) continuation_mode: ContinuationMode,
    /// Marks whether the original prefix has already been emitted.
    pub(in crate::wrap) used_prefix: bool,
    /// Controls whether later continuation prose can join this segment.
    pub(in crate::wrap) tail_reflow: TailReflow,
}

/// Controls how a pending prefixed continuation should be joined or emitted.
#[derive(Debug, PartialEq)]
pub(in crate::wrap) enum ContinuationMode {
    /// Join continuations using normal Markdown soft-break spacing.
    Normalize,
    /// Join without adding a synthetic space after an opener at EOL.
    TightCodeSpan,
    /// Emit the original source lines instead of rewrapping ambiguous input.
    VerbatimFlush,
}

/// Records whether a resolved span may absorb later continuation prose.
#[derive(Debug, PartialEq)]
pub(in crate::wrap) enum TailReflow {
    /// Continue buffering prose until the prefixed block ends.
    Allowed,
    /// Flush after span resolution because the input closed and reopened spans.
    Disallowed,
}

/// Selects the original or continuation prefix for the next emitted segment.
pub(in crate::wrap) fn pending_prefix_for_next_segment(pending: &mut PendingPrefix) -> String {
    if pending.used_prefix {
        continuation_prefix_for(
            pending.prefix.as_str(),
            pending.repeat_prefix,
            pending.outer_prefix.as_deref(),
        )
    } else {
        pending.used_prefix = true;
        pending.prefix.clone()
    }
}

/// Builds the visual continuation prefix for a parsed Markdown prefix.
pub(in crate::wrap) fn continuation_prefix_for(
    prefix: &str,
    repeat_prefix: bool,
    outer_prefix: Option<&str>,
) -> String {
    if repeat_prefix {
        return prefix.to_owned();
    }

    let prefix_width = width::measure(prefix);
    if let Some(outer_prefix) = outer_prefix {
        let outer_width = width::measure(outer_prefix);
        return format!(
            "{outer_prefix}{}",
            " ".repeat(width::remaining(prefix_width, outer_width))
        );
    }
    let indent_str = crate::textproc::leading_indent(prefix);
    let indent_width = width::measure(indent_str);
    format!(
        "{}{}",
        indent_str,
        " ".repeat(width::remaining(prefix_width, indent_width))
    )
}

impl ParagraphWriter<'_> {
    /// Buffers a prefixed line so later continuation lines are reflowed with it.
    ///
    /// The buffered line is emitted by `flush_paragraph` through
    /// `append_stable_pending_prefix`, whose two-stage reflow is deterministic
    /// for the same prefix, rest, and available width.
    pub(super) fn defer_prefix_line(
        &mut self,
        state: &mut ParagraphState,
        prefix_line: &PrefixLine<'_>,
        open_fence_len: Option<usize>,
        continuation_mode: ContinuationMode,
    ) {
        let prefix = prefix_line.prefix.as_ref().to_owned();
        let prefix_width = width::measure(prefix.as_str());
        state.pending_prefix = Some(PendingPrefix {
            prefix,
            rest: prefix_line.rest.to_owned(),
            original_lines: vec![format!(
                "{prefix}{rest}",
                prefix = prefix_line.prefix.as_ref(),
                rest = prefix_line.rest,
            )],
            synthetic_join_spaces: Vec::new(),
            rest_width: width::available(self.width, prefix_width),
            repeat_prefix: prefix_line.repeat_prefix,
            outer_prefix: prefix_line.outer_prefix.as_deref().map(ToOwned::to_owned),
            hard_break: false,
            open_fence_len,
            code_parentheses: code_parenthesis_depth(prefix_line.rest),
            continuation_mode,
            used_prefix: false,
            tail_reflow: TailReflow::Allowed,
        });
    }
}

/// Count parentheses in the active span once when its buffer is seeded.
pub(in crate::wrap) fn code_parenthesis_depth(text: &str) -> usize {
    crate::wrap::tokenize::parse_open_code_span(text)
        .map_or(0, |(_, tail)| extend_parenthesis_depth(0, tail))
}

/// Advance the active span depth over one newly appended chunk.
pub(in crate::wrap) fn extend_parenthesis_depth(depth: usize, text: &str) -> usize {
    #[cfg(test)]
    PARENTHESIS_BYTES.with(|count| count.set(count.get() + text.len()));
    text.bytes().fold(depth, |depth, byte| match byte {
        b'(' => depth.saturating_add(1),
        b')' => depth.saturating_sub(1),
        _ => depth,
    })
}

#[cfg(test)]
thread_local! {
    /// Per-test work accounting for the parenthesis scan, including reseeding.
    static PARENTHESIS_BYTES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Reset the calling test thread's scan accounting and return its prior value.
#[cfg(test)]
pub(in crate::wrap) fn take_parenthesis_bytes() -> usize {
    PARENTHESIS_BYTES.with(|count| count.replace(0))
}

impl PendingPrefix {
    /// Update the depth from one chunk, resetting after a close and reopen.
    pub(in crate::wrap) fn parentheses_after(&self, text: &str) -> usize {
        let old_fence = self.open_fence_len.unwrap_or(0);
        if old_fence == 0 {
            return code_parenthesis_depth(text);
        }
        if let Some(end) = crate::wrap::tokenize::position_after_close(text, 0, old_fence) {
            return code_parenthesis_depth(&text[end..]);
        }
        extend_parenthesis_depth(self.code_parentheses, text)
    }
}
