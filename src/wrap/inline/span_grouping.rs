//! Token-span grouping for inline wrapping.
//!
//! These helpers decide where one logical wrap token ends and the next begins,
//! coupling opening punctuation, inline code, links, dates, and GFM footnote
//! references into atomic spans. They also report the grouping decisions that
//! carry diagnostic value as domain `Event` values, leaving the translation to
//! `tracing` to the adapter.
//!
//! `wrapping` consumes the spans produced here and turns them into fitted
//! lines; the two are separate modules so each stays a readable size.

use unicode_width::UnicodeWidthStr;

use super::{
    coupling_report::{emit_footnote_reference_coupling, emit_whitespace_footnote_coupling},
    predicates::{
        is_inline_code_token,
        is_opening_punct,
        is_trailing_punctuation_token,
        is_whitespace_token,
        looks_like_bracketed_reference,
        looks_like_footnote_ref,
        looks_like_link,
    },
    span_helpers::{
        SpanCursor,
        SpanKind,
        absorb_token_and_trailing_punctuation,
        date_token_span,
        extend_punctuation,
        merge_code_span,
        should_couple_whitespace,
        try_couple_bracketed_reference,
        try_couple_footnote_reference,
        try_couple_inline_link_after_opener,
    },
};
use crate::wrap::observer::{Event, ObserverHandle};

/// Returns whether `token` begins with a matched inline code fence, optionally
/// followed by a non-whitespace suffix such as an inflectional affix.
fn has_inline_code_structure(token: &str) -> bool {
    super::fragment::has_inline_code_structure(token)
}

/// Returns whether `token` is an inline code span, including the bare and
/// suffixed forms `has_inline_code_structure` recognizes.
fn is_code_token(token: &str) -> bool {
    is_inline_code_token(token) || has_inline_code_structure(token)
}

/// A coupling decision about the token at `end`, ready to be reported.
#[derive(Clone, Copy)]
pub(super) struct CouplingReport<'a> {
    /// The token stream the decision was made over.
    pub(super) tokens: &'a [String],
    /// The index of the token the decision concerns.
    pub(super) end: usize,
    /// The classification of the span so far.
    pub(super) kind: SpanKind,
    /// Whether the token was coupled into the span.
    pub(super) coupled: bool,
}

/// Returns the span kind an opening punctuation token couples to, if any.
///
/// Only `[` introduces a bare bracket reference, so other openers stay ordinary
/// prose even when the token that follows closes like a reference.
fn opening_coupling_kind(opener: &str, next: &str) -> Option<SpanKind> {
    if is_code_token(next) {
        Some(SpanKind::Code)
    } else if looks_like_link(next) {
        Some(SpanKind::Link)
    } else if opener == "[" && looks_like_bracketed_reference(next) {
        Some(SpanKind::BracketedRef)
    } else {
        None
    }
}

/// Returns the span kind implied by a single token, ignoring punctuation.
fn first_token_kind(token: &str, observer: &mut ObserverHandle<'_>) -> SpanKind {
    if is_code_token(token) {
        SpanKind::Code
    } else if looks_like_link(token) {
        SpanKind::Link
    } else if looks_like_footnote_ref(token, observer) {
        SpanKind::FootnoteRef
    } else {
        SpanKind::General
    }
}

impl<'a> SpanCursor<'a> {
    /// Start with the checked first token. Forward coupling must precede
    /// classification because the first token can itself be an atomic span.
    fn initial_token_span(
        tokens: &'a [String],
        start: usize,
        observer: &mut ObserverHandle<'_>,
    ) -> Option<Self> {
        let first = tokens.get(start)?.as_str();
        let mut cursor = Self {
            tokens,
            end: start + 1,
            width: UnicodeWidthStr::width(first),
            kind: SpanKind::General,
        };
        if !cursor.couple_opening_punctuation(first) {
            cursor.couple_unspaced_before_code(first);
        }
        cursor.classify_first_token(start, first, observer);
        Some(cursor)
    }

    /// Keep a lone opener with the code, link or reference it introduces.
    fn couple_opening_punctuation(&mut self, first: &str) -> bool {
        if !first.chars().all(is_opening_punct) {
            return false;
        }
        let Some(kind) = self
            .tokens
            .get(self.end)
            .and_then(|next| opening_coupling_kind(first, next))
        else {
            return false;
        };
        self.kind = kind;
        absorb_token_and_trailing_punctuation(self);
        true
    }

    /// Rejoining an unspaced seam introduces a space, so only whitespace
    /// may break immediately before a code span.
    fn couple_unspaced_before_code(&mut self, first: &str) {
        if !is_whitespace_token(first)
            && self
                .tokens
                .get(self.end)
                .is_some_and(|next| is_code_token(next))
        {
            self.kind = SpanKind::Code;
            absorb_token_and_trailing_punctuation(self);
        }
    }

    /// Plain prose retains the forward coupling chosen above. A bare
    /// backtick starts a run whose closing delimiter must be scanned.
    fn classify_first_token(
        &mut self,
        start: usize,
        first: &str,
        observer: &mut ObserverHandle<'_>,
    ) {
        if first == "`" {
            self.kind = SpanKind::Code;
            self.end = merge_code_span(self.tokens, start, &mut self.width);
            return;
        }
        let kind = first_token_kind(first, observer);
        if kind != SpanKind::General {
            self.kind = kind;
            self.end = extend_punctuation(self.tokens, self.end, &mut self.width);
        }
    }

    /// Couples a whitespace run to the span when the following token requires it.
    ///
    /// Returns `false` when the run ends the span, which stops grouping.
    fn couple_whitespace(&mut self, token: &str, observer: &mut ObserverHandle<'_>) -> bool {
        let next_token = self.tokens.get(self.end + 1);
        let following_token = self.tokens.get(self.end + 2);
        let should_couple =
            should_couple_whitespace(self.kind, next_token, following_token, observer);
        emit_whitespace_footnote_coupling(
            CouplingReport {
                tokens: self.tokens,
                end: self.end,
                kind: self.kind,
                coupled: should_couple,
            },
            observer,
        );
        if !should_couple {
            return false;
        }
        self.width += UnicodeWidthStr::width(token);
        self.end += 1;
        true
    }

    /// Absorbs a trailing punctuation token when the span is atomic.
    ///
    /// Returns `false` when the span is plain prose, which stops grouping.
    fn absorb_trailing_punctuation(&mut self, token: &str) -> bool {
        if !matches!(
            self.kind,
            SpanKind::Code | SpanKind::Link | SpanKind::FootnoteRef
        ) {
            return false;
        }
        self.width += UnicodeWidthStr::width(token);
        self.end += 1;
        true
    }

    /// Couples an adjacent link, bracket reference, or footnote marker.
    ///
    /// Returns `false` when the token starts a new span instead.
    fn couple_adjacent_atomic(&mut self, observer: &mut ObserverHandle<'_>) -> bool {
        if try_couple_inline_link_after_opener(self) {
            return true;
        }

        // A bare bracket reference couples to its opener for the same reason
        // footnote markers do: the opener can follow an atomic span directly, and
        // leaving `[` in the preceding span would strand it at a line end.
        if try_couple_bracketed_reference(self) {
            return true;
        }

        // Footnote markers must be coupled before consecutive link/code chaining;
        // otherwise `[^N]` stays a separate wrap token even when punctuation is
        // already attached to the preceding atomic span. The report describes the
        // decision, so it is built before the coupling moves the cursor.
        let report = CouplingReport {
            tokens: self.tokens,
            end: self.end,
            kind: self.kind,
            coupled: false,
        };
        let coupled = try_couple_footnote_reference(self, observer);
        emit_footnote_reference_coupling(CouplingReport { coupled, ..report }, observer);
        coupled
    }

    /// Absorbs a chained link or code token of the same kind as the span.
    ///
    /// Returns `false` when the token does not continue the span.
    fn absorb_chained_atomic(&mut self, token: &str) -> bool {
        let same_kind = match self.kind {
            SpanKind::Link => looks_like_link(token),
            SpanKind::Code => is_code_token(token),
            SpanKind::General | SpanKind::FootnoteRef | SpanKind::BracketedRef => false,
        };
        if same_kind {
            absorb_token_and_trailing_punctuation(self);
        }
        same_kind
    }

    /// Each successful transition advances the exclusive end. The borrowed
    /// token comes from the source stream and remains valid as the cursor moves.
    fn advance(&mut self, observer: &mut ObserverHandle<'_>) -> bool {
        let Some(token) = self.tokens.get(self.end) else {
            return false;
        };
        if is_whitespace_token(token) {
            return self.couple_whitespace(token, observer);
        }
        if is_trailing_punctuation_token(token) {
            return self.absorb_trailing_punctuation(token);
        }
        self.couple_adjacent_atomic(observer) || self.absorb_chained_atomic(token)
    }
}

/// Finds the next logical token group starting at `start`.
///
/// `tokens` is the segmented inline token stream and `start` is the first
/// token in the next candidate group. The return value is `(end, width)`,
/// where `end` is the exclusive end index of the grouped inline code span,
/// link, or plain fragment, and `width` is its Unicode display width. An absent
/// first token returns `(start, 0)`, even for `usize::MAX`.
#[cfg(test)]
pub(in crate::wrap) fn determine_token_span(tokens: &[String], start: usize) -> (usize, usize) {
    determine_token_span_observed(tokens, start, &mut None)
}

/// Finds the next logical token group starting at `start`, reporting the
/// grouping decisions that carry diagnostic value.
///
/// `tokens` is the segmented inline token stream and `start` is the first token
/// in the next candidate group. The return value is `(end, width)`, where `end`
/// is the exclusive end index of the grouped inline code span, link, date
/// sequence, or plain fragment, and `width` is its Unicode display width.
///
/// A missing first token returns `(start, 0)` before any arithmetic or
/// observation. For example, an empty stream at zero yields `(0, 0)`.
///
/// Events are reported only when `observer` is `Some`; with `None` the grouping
/// is identical and nothing is emitted, because the observer is a diagnostics
/// channel and never participates in layout.
///
/// `pub(in crate::wrap::inline)` so the span-helper tracing tests can group
/// tokens with a live observer attached; production callers reach this through
/// `wrap_preserving_code_observed`.
pub(in crate::wrap::inline) fn determine_token_span_observed(
    tokens: &[String],
    start: usize,
    observer: &mut ObserverHandle<'_>,
) -> (usize, usize) {
    if start >= tokens.len() {
        return (start, 0);
    }
    if let Some((end, width)) = date_token_span(tokens, start, observer) {
        if let Some(observer) = observer.as_deref_mut() {
            observer.observe(Event::DateSequenceGrouped { start, end, width });
        }
        return (end, width);
    }

    let Some(mut cursor) = SpanCursor::initial_token_span(tokens, start, observer) else {
        return (start, 0);
    };
    while cursor.advance(observer) {}
    (cursor.end, cursor.width)
}
