//! State carried while a prefixed inline-code span crosses source lines.
//!
//! The types and prefix helpers here are owned by paragraph continuation
//! handling. Callers outside `wrap` must use `wrap_text` rather than composing
//! this internal state directly.

use std::borrow::Cow;

use unicode_width::UnicodeWidthStr;

use super::{ParagraphState, ParagraphWriter, PrefixLine};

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
    /// Describes how continuation lines retain their Markdown prefix.
    pub(in crate::wrap) continuation: PrefixContinuation<'static>,
    /// Marks a closing continuation with a Markdown hard break.
    pub(in crate::wrap) hard_break: bool,
    /// Stores the active inline-code fence length.
    pub(in crate::wrap) open_fence_len: Option<usize>,
    /// Controls normalization versus verbatim fallback.
    pub(in crate::wrap) continuation_mode: ContinuationMode,
    /// Marks whether the original prefix has already been emitted.
    pub(in crate::wrap) used_prefix: bool,
    /// Controls whether later continuation prose can join this segment.
    pub(in crate::wrap) tail_reflow: TailReflow,
}

/// Gives each supported Markdown prefix one explicit continuation policy.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::wrap) enum PrefixContinuation<'a> {
    /// Align later lines under a list or footnote's content.
    Indent,
    /// Repeat an enclosing blockquote and align under an inner list or footnote.
    RepeatOuter(Cow<'a, str>),
    /// Repeat the complete prefix stored by the line or pending state.
    RepeatWhole,
}

impl PrefixContinuation<'_> {
    /// Returns whether continuation lines repeat the complete prefix.
    pub(in crate::wrap) fn repeats_whole_prefix(&self) -> bool { matches!(self, Self::RepeatWhole) }

    /// Returns whether this policy matches the pending outer blockquote.
    pub(in crate::wrap) fn matches_blockquote(
        &self,
        full_prefix: &str,
        blockquote_prefix: &str,
    ) -> bool {
        match self {
            Self::Indent => false,
            Self::RepeatOuter(outer_prefix) => outer_prefix.as_ref() == blockquote_prefix,
            Self::RepeatWhole => full_prefix == blockquote_prefix,
        }
    }

    /// Copies borrowed continuation context into owned pending state.
    fn into_owned(self) -> PrefixContinuation<'static> {
        match self {
            Self::Indent => PrefixContinuation::Indent,
            Self::RepeatOuter(outer_prefix) => {
                PrefixContinuation::RepeatOuter(Cow::Owned(outer_prefix.into_owned()))
            }
            Self::RepeatWhole => PrefixContinuation::RepeatWhole,
        }
    }

    /// Borrows the continuation context while emitting a pending prefix.
    pub(in crate::wrap) fn as_borrowed(&self) -> PrefixContinuation<'_> {
        match self {
            Self::Indent => PrefixContinuation::Indent,
            Self::RepeatOuter(outer_prefix) => {
                PrefixContinuation::RepeatOuter(Cow::Borrowed(outer_prefix.as_ref()))
            }
            Self::RepeatWhole => PrefixContinuation::RepeatWhole,
        }
    }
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
        continuation_prefix_for(pending.prefix.as_str(), &pending.continuation)
    } else {
        pending.used_prefix = true;
        pending.prefix.clone()
    }
}

/// Builds the visual continuation prefix for a parsed Markdown prefix.
pub(in crate::wrap) fn continuation_prefix_for(
    prefix: &str,
    continuation: &PrefixContinuation<'_>,
) -> String {
    match continuation {
        PrefixContinuation::Indent => {
            let prefix_width = UnicodeWidthStr::width(prefix);
            let indent_str = crate::textproc::leading_indent(prefix);
            let indent_width = UnicodeWidthStr::width(indent_str);
            format!("{}{}", indent_str, " ".repeat(prefix_width - indent_width))
        }
        PrefixContinuation::RepeatOuter(outer_prefix) => {
            let prefix_width = UnicodeWidthStr::width(prefix);
            let outer_width = UnicodeWidthStr::width(outer_prefix.as_ref());
            format!(
                "{}{spaces}",
                outer_prefix,
                spaces = " ".repeat(prefix_width.saturating_sub(outer_width))
            )
        }
        PrefixContinuation::RepeatWhole => prefix.to_owned(),
    }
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
        let prefix_width = UnicodeWidthStr::width(prefix.as_str());
        state.pending_prefix = Some(PendingPrefix {
            prefix,
            rest: prefix_line.rest.to_owned(),
            original_lines: vec![format!(
                "{prefix}{rest}",
                prefix = prefix_line.prefix.as_ref(),
                rest = prefix_line.rest,
            )],
            synthetic_join_spaces: Vec::new(),
            rest_width: self.width.saturating_sub(prefix_width).max(1),
            continuation: prefix_line.continuation.clone().into_owned(),
            hard_break: false,
            open_fence_len,
            continuation_mode,
            used_prefix: false,
            tail_reflow: TailReflow::Allowed,
        });
    }
}
