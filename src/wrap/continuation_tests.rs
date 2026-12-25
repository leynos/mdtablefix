//! Unit tests and scenario bindings for pending-prefix continuation decisions.
//!
//! The plain unit tests drive the continuation helpers directly. The scenario
//! bindings at the end serve the first two scenarios of
//! `tests/features/continuation_transition_fields.feature`, which read the
//! crate-private capture subscriber; the third reads only the public
//! `wrap_text` boundary and is bound under `tests/`.

use std::borrow::Cow;

use super::*;

fn pending_prefix(
    continuation_mode: ContinuationMode,
    rest: &str,
    rest_width: usize,
) -> PendingPrefix {
    PendingPrefix {
        prefix: "- ".to_owned(),
        rest: rest.to_owned(),
        original_lines: vec![format!("- {rest}")],
        synthetic_join_spaces: Vec::new(),
        rest_width,
        repeat_prefix: false,
        outer_prefix: None,
        hard_break: false,
        open_fence_len: Some(1),
        continuation_mode,
        used_prefix: false,
        tail_reflow: TailReflow::Allowed,
    }
}

fn state_with_pending(pending: PendingPrefix) -> ParagraphState {
    let mut state = ParagraphState::default();
    state.pending_prefix = Some(pending);
    state
}

#[test]
fn should_emit_verbatim_for_width_only_when_join_would_overflow() {
    let rest = "`EngineConnector::connect(socket: impl AsRef<str>)";
    let text = " -> Result<Docker, PodbotError>`";
    let overflowing = state_with_pending(pending_prefix(ContinuationMode::Normalize, rest, 40));
    let fitting = state_with_pending(pending_prefix(ContinuationMode::Normalize, rest, 120));

    assert!(should_emit_verbatim_for_width(text, &overflowing));
    assert!(!should_emit_verbatim_for_width(text, &fitting));
}

#[test]
fn apply_continuation_chunk_emits_overwidth_continuation_verbatim() {
    let mut out = Vec::new();
    let mut writer = ParagraphWriter::new(&mut out, 80);
    let rest = "`EngineConnector::connect(socket: impl AsRef<str>)";
    let mut state = state_with_pending(pending_prefix(ContinuationMode::Normalize, rest, 40));

    apply_continuation_chunk(
        " -> Result<Docker, PodbotError>`",
        "  -> Result<Docker, PodbotError>`",
        false,
        &mut writer,
        &mut state,
    );

    assert_eq!(
        out,
        vec![
            "- `EngineConnector::connect(socket: impl AsRef<str>)",
            "  -> Result<Docker, PodbotError>`",
        ]
    );
    assert!(state.pending_prefix.is_none());
}

#[test]
fn apply_continuation_chunk_preserves_original_lines_for_verbatim_flush() {
    let mut out = Vec::new();
    let mut writer = ParagraphWriter::new(&mut out, 80);
    let mut pending = pending_prefix(ContinuationMode::VerbatimFlush, "rewritten `a", 3);
    pending.original_lines = vec!["- original `a".to_owned()];
    let mut state = state_with_pending(pending);

    apply_continuation_chunk("b`", "  b`", false, &mut writer, &mut state);

    assert_eq!(out, vec!["- original `a", "  b`"]);
    assert!(state.pending_prefix.is_none());
}

#[test]
fn handle_prefix_line_selects_tight_mode_for_opener_at_eol() {
    let mut out = Vec::new();
    let mut writer = ParagraphWriter::new(&mut out, 80);
    let mut state = ParagraphState::default();
    let line = PrefixLine {
        prefix: Cow::Borrowed("- "),
        rest: "run `",
        repeat_prefix: false,
        outer_prefix: None,
    };

    writer.handle_prefix_line(&mut state, &line);

    assert!(matches!(
        state
            .pending_prefix
            .map(|pending| pending.continuation_mode),
        Some(ContinuationMode::TightCodeSpan)
    ));
}

#[test]
fn handle_prefix_line_selects_normal_mode_for_nonempty_tail() {
    let mut out = Vec::new();
    let mut writer = ParagraphWriter::new(&mut out, 80);
    let mut state = ParagraphState::default();
    let line = PrefixLine {
        prefix: Cow::Borrowed("- "),
        rest: "run `code",
        repeat_prefix: false,
        outer_prefix: None,
    };

    writer.handle_prefix_line(&mut state, &line);

    assert!(matches!(
        state
            .pending_prefix
            .map(|pending| pending.continuation_mode),
        Some(ContinuationMode::Normalize)
    ));
}

#[test]
fn update_span_state_selects_verbatim_flush_for_word_tail_after_close() {
    let mut pending = pending_prefix(ContinuationMode::Normalize, "`foo", 80);

    let update = update_span_state("bar`baz", 0, &mut pending);

    assert!(matches!(update, SpanStateUpdate::Flush));
    assert!(matches!(
        pending.continuation_mode,
        ContinuationMode::VerbatimFlush
    ));
}

#[test]
fn scan_continuation_filter_distinguishes_closed_and_open_spans() {
    let closed = scan_continuation_span_state("no backticks here", 0);
    assert_eq!(closed, Some(0));
    assert_eq!(closed.filter(|len| *len > 0), None);

    let still_open = scan_continuation_span_state("text `more", 0);
    assert_eq!(still_open, Some(0));
    assert_eq!(still_open.filter(|len| *len > 0), None);
    assert_eq!(
        parse_open_code_span("text `more").map(|(len, _)| len),
        Some(1)
    );
}

/// Runs `document` through [`crate::wrap::wrap_text`] under a capture subscriber.
///
/// Returns the wrapped lines beside the spans the run created, so a test can
/// compare the lines with a run made under no subscriber.
fn capture_wrap(
    document: &[String],
    width: usize,
) -> (
    Vec<String>,
    Vec<crate::process::transition_capture::CapturedSpan>,
) {
    crate::process::transition_capture::capturing(
        tracing::level_filters::LevelFilter::TRACE,
        || crate::wrap::wrap_text(document, width),
    )
}

/// The capture subscriber is reachable from `wrap` tests through the
/// `#[cfg(test)]` re-export, and capturing a wrap leaves its output unchanged.
#[test]
fn captured_wrap_matches_plain_wrap_text() {
    let document = [
        "- item `code".to_owned(),
        "  continued across lines`".to_owned(),
    ];

    let (captured, _spans) = capture_wrap(&document, 80);
    let plain = crate::wrap::wrap_text(&document, 80);

    assert_eq!(
        captured, plain,
        "installing the capture subscriber must not change the wrapped lines"
    );
}

// ---------------------------------------------------------------------------
// Scenario bindings for the first two scenarios of
// `tests/features/continuation_transition_fields.feature`. The third scenario
// reads only the public `wrap_text` boundary and is bound under `tests/`.
// ---------------------------------------------------------------------------

use rstest_bdd_macros::{given, then, when};
use tracing::level_filters::LevelFilter;

use crate::{
    process::transition_capture::{CapturedSpan, capturing},
    wrap::wrap_text,
};

/// The state one scenario accumulates: the document, its width, and the spans
/// the run created.
#[derive(Default)]
pub struct TransitionState {
    /// The source lines the scenario wraps.
    lines: Vec<String>,
    /// The wrap width the scenario uses.
    width: usize,
    /// The spans the last run created.
    spans: Vec<CapturedSpan>,
}

impl TransitionState {
    /// Wraps the accumulated lines at `width` under the capture subscriber.
    fn run(&mut self) {
        let (_, spans) = capturing(LevelFilter::TRACE, || wrap_text(&self.lines, self.width));
        self.spans = spans;
    }

    /// Finds the one transition span named `name`, or reports its absence.
    fn boundary(&self, name: &str) -> Result<&CapturedSpan, String> {
        self.spans
            .iter()
            .find(|span| span.is_transition() && span.name == name)
            .ok_or_else(|| format!("the run captured no {name} transition span"))
    }
}

#[given("a checklist item whose inline code span is still open at end of line")]
fn checklist_open_at_eol(state: &mut TransitionState) {
    state.lines = vec!["- [x] Run `".to_owned()];
    state.width = 80;
}

#[given("a bullet item that deferred with no open code span")]
fn bullet_deferred(state: &mut TransitionState) {
    state.lines =
        vec!["- item text that is long enough to wrap onto a tail line beyond width".to_owned()];
    state.width = 40;
}

#[when("the next source line continues the span without closing it")]
fn continues_span(state: &mut TransitionState) {
    state.lines.push("  cargo test".to_owned());
    state.run();
}

#[when("the next source line opens a code span without closing it")]
fn opens_span(state: &mut TransitionState) {
    state.lines.push("  aaa `a".to_owned());
    state.run();
}

#[then("the continuation boundary reports the mode it held on entry")]
fn continuation_reports_entry_mode(state: &TransitionState) -> Result<(), String> {
    let span = state.boundary("apply_continuation_chunk")?;
    assert_eq!(
        span.text("transition.state.before"),
        Some("TightCodeSpan"),
        "the continuation span must record the TightCodeSpan mode held on entry"
    );
    Ok(())
}

#[then("the span-state boundary reports that the span is still open")]
fn span_state_reports_still_open(state: &TransitionState) -> Result<(), String> {
    let span = state.boundary("update_span_state")?;
    assert_eq!(
        span.text("transition.outcome"),
        Some("still_open"),
        "the span-state span must record the still_open outcome"
    );
    Ok(())
}

#[then("the span-state boundary reports a close-and-reopen outcome")]
fn span_state_reports_close_and_reopen(state: &TransitionState) -> Result<(), String> {
    let span = state.boundary("update_span_state")?;
    assert_eq!(
        span.text("transition.outcome"),
        Some("closed_and_reopened"),
        "the span-state span must record the closed_and_reopened outcome"
    );
    Ok(())
}

#[then("a reopen boundary is reported beneath the same continuation boundary")]
fn reopen_beneath_continuation(state: &TransitionState) -> Result<(), String> {
    let continuation = state.boundary("apply_continuation_chunk")?;
    let reopen = state.boundary("reopen_pending_span")?;
    assert_eq!(
        reopen.parent,
        Some(continuation.id),
        "the reopen span must be a child of the continuation span"
    );
    Ok(())
}

/// Keeps the feature file these bindings serve part of the build, so a
/// rename or move fails compilation rather than silently skipping scenarios.
const _: &str = include_str!("../../tests/features/continuation_transition_fields.feature");

#[test_macros::allow_fixture_expansion_lints]
#[rstest::fixture]
fn state() -> TransitionState { TransitionState::default() }

#[rstest_bdd_macros::scenario(
    path = "tests/features/continuation_transition_fields.feature",
    name = "A continuation line that keeps a code span open"
)]
fn keeps_span_open(#[from(state)] _state: TransitionState) {}

#[rstest_bdd_macros::scenario(
    path = "tests/features/continuation_transition_fields.feature",
    name = "A continuation line defers with no open span and a later line opens one"
)]
fn defers_then_opens(#[from(state)] _state: TransitionState) {}
