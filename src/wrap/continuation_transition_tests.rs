//! Table and fidelity tests for the continuation transition spans.
//!
//! Every return path of the three continuation boundaries declares the four
//! `transition.*` fields and records its outcome exactly once. The tables
//! assert the field set per path, the label helpers against an independent
//! spelling, and the entry mode on the two paths where the call itself changes
//! the held mode.
//!
//! Two rows are driven directly and marked defensive because production cannot
//! reach them: the "no pending prefix" exit of `apply_continuation_chunk`, and
//! `reopen_pending_span`'s `already_closed` return, which probe 2 could not
//! produce from any `ClosedAndReopened` chunk.

use std::collections::BTreeSet;

use pretty_assertions::assert_eq;
use rstest::rstest;
use tracing::level_filters::LevelFilter;

use super::{
    ContinuationMode::{self, Normalize, TightCodeSpan, VerbatimFlush},
    ParagraphState,
    ParagraphWriter,
    PendingPrefix,
    SpanStateUpdate,
    TailReflow,
    apply_continuation_chunk,
    reopen_pending_span,
    update_span_state,
};
use crate::process::transition_capture::{CapturedSpan, Via, capturing};

/// The four fields every continuation transition boundary declares.
const CONTRACTED_FIELDS: [&str; 4] = [
    "transition.name",
    "transition.state.before",
    "transition.event",
    "transition.outcome",
];

/// The buffered state a row starts from.
#[derive(Clone, Copy)]
enum Buf {
    /// A held single-backtick fence with the buffer `` `open ``.
    Open,
    /// A wide buffer at width 40 for the width-triggered verbatim exit.
    Overwide,
    /// A tail-deferred buffer holding no open fence.
    Deferred,
}

impl Buf {
    /// Builds the pending prefix this shape starts from in `mode`.
    fn build(self, mode: ContinuationMode) -> PendingPrefix {
        let (rest, width, fence) = match self {
            Self::Open => ("`open", 80, Some(1)),
            Self::Overwide => (
                "`EngineConnector::connect(socket: impl AsRef<str>)",
                40,
                Some(1),
            ),
            Self::Deferred => ("item text", 80, None),
        };
        pending_prefix(mode, rest, width, fence)
    }
}

/// Builds a pending prefix with a held fence of width `fence_len`; `None` is
/// the tail-deferred shape, the only one from which a chunk can reopen a span.
fn pending_prefix(
    mode: ContinuationMode,
    rest: &str,
    width: usize,
    fence_len: Option<usize>,
) -> PendingPrefix {
    PendingPrefix {
        prefix: "- ".to_owned(),
        rest: rest.to_owned(),
        original_lines: vec![format!("- {rest}")],
        synthetic_join_spaces: Vec::new(),
        rest_width: width,
        repeat_prefix: false,
        outer_prefix: None,
        hard_break: false,
        open_fence_len: fence_len,
        continuation_mode: mode,
        used_prefix: false,
        tail_reflow: TailReflow::Allowed,
    }
}

/// Runs one `apply_continuation_chunk` call under a capture subscriber.
///
/// The row names only the continuation text; the source line it continues is
/// always that text under a two-space prefix, so the helper derives it.
fn capture_chunk(
    mode: Option<ContinuationMode>,
    buffer: Buf,
    text: &str,
    hard_break: bool,
) -> Vec<CapturedSpan> {
    let source = format!("  {text}");
    let mut out = Vec::new();
    let mut writer = ParagraphWriter::new(&mut out, 80);
    let ((), spans) = capturing(LevelFilter::TRACE, || {
        let mut state = ParagraphState::default();
        state.pending_prefix = mode.map(|mode| buffer.build(mode));
        apply_continuation_chunk(text, &source, hard_break, &mut writer, &mut state);
    });
    spans
}

/// Runs one `update_span_state` call under a capture subscriber.
fn capture_update(mode: ContinuationMode, buffer: Buf, chunk: &str) -> Vec<CapturedSpan> {
    let ((), spans) = capturing(LevelFilter::TRACE, || {
        let mut pending = buffer.build(mode);
        let _update = update_span_state(chunk, 0, &mut pending);
    });
    spans
}

/// Runs one `reopen_pending_span` call under a capture subscriber.
fn capture_reopen(
    mode: ContinuationMode,
    rest: &str,
    split_at: usize,
    new_len: usize,
) -> Vec<CapturedSpan> {
    let mut out = Vec::new();
    let mut writer = ParagraphWriter::new(&mut out, 80);
    let ((), spans) = capturing(LevelFilter::TRACE, || {
        let mut pending = pending_prefix(mode, rest, 80, Some(1));
        let _already_closed = reopen_pending_span(&mut writer, &mut pending, split_at, new_len);
    });
    spans
}

/// The continuation boundary a table row exercises, with its event label.
#[derive(Clone, Copy)]
enum Boundary {
    /// `apply_continuation_chunk`, entering on one continuation line.
    Chunk,
    /// `update_span_state`, entering on one joined chunk.
    Update,
    /// `reopen_pending_span`, entering on one reopened span.
    Reopen,
}

impl Boundary {
    /// The span name this boundary records.
    fn name(self) -> &'static str {
        match self {
            Self::Chunk => "apply_continuation_chunk",
            Self::Update => "update_span_state",
            Self::Reopen => "reopen_pending_span",
        }
    }

    /// The event label the transition this boundary records declares.
    fn event(self) -> &'static str {
        match self {
            Self::Chunk => "continuation_line",
            Self::Update => "chunk_joined",
            Self::Reopen => "span_reopened",
        }
    }
}

/// Checks one row's boundary span against the four contracted fields.
///
/// `before` is absent only on the defensive no-pending exit, where the entry
/// mode is unrecorded.
fn check_row(
    spans: &[CapturedSpan],
    boundary: Boundary,
    before: Option<&str>,
    outcome: &str,
) -> Result<(), String> {
    let name = boundary.name();
    let event = boundary.event();
    let boundaries = spans
        .iter()
        .filter(|span| span.is_transition() && span.name == name)
        .collect::<Vec<_>>();
    let [captured] = boundaries.as_slice() else {
        return Err(format!(
            "the {name} row for outcome {outcome} captured {} {name} spans, expected one",
            boundaries.len()
        ));
    };
    for (field, expected) in [
        ("transition.name", Some(name)),
        ("transition.state.before", before),
        ("transition.event", Some(event)),
        ("transition.outcome", Some(outcome)),
    ] {
        assert_eq!(
            captured.text(field),
            expected,
            "the {name} row for outcome {outcome} must record {field} as {expected:?}"
        );
    }
    for field in CONTRACTED_FIELDS {
        if before.is_none() && field == "transition.state.before" {
            continue;
        }
        let value = captured
            .value(field)
            .ok_or_else(|| format!("the {name} row for outcome {outcome} recorded no {field}"))?;
        assert_eq!(
            value.via,
            Via::Str,
            "the {field} value on the {name} row must arrive as a string, not Debug output"
        );
    }
    let declared = CONTRACTED_FIELDS.map(str::to_owned).to_vec();
    assert_eq!(
        captured.declared, declared,
        "the {name} row for outcome {outcome} must declare exactly the four contracted fields"
    );
    assert_eq!(
        captured.record_count("transition.outcome"),
        1,
        "the {name} row for outcome {outcome} must record its outcome exactly once"
    );
    assert!(
        !captured.declares("transition.error"),
        "the {name} boundary is infallible and must not declare transition.error"
    );
    Ok(())
}

/// The entry-mode label written out literally, independently of the
/// implementation that records it.
fn label_of(mode: &ContinuationMode) -> &'static str {
    match mode {
        Normalize => "Normalize",
        TightCodeSpan => "TightCodeSpan",
        VerbatimFlush => "VerbatimFlush",
    }
}

#[rstest]
#[case((Some(VerbatimFlush), Buf::Overwide, "b`", false, "emitted_verbatim"))]
#[case((
    Some(Normalize),
    Buf::Overwide,
    " -> Result<Docker, PodbotError>`",
    false,
    "emitted_verbatim",
))]
#[case((None, Buf::Open, "x", false, "no_pending_prefix"))]
#[case((Some(Normalize), Buf::Open, "", false, "empty_chunk"))]
#[case((Some(Normalize), Buf::Open, " more", false, "kept_buffering"))]
#[case((Some(Normalize), Buf::Deferred, "aaa `a", false, "split"))]
#[case((Some(Normalize), Buf::Open, "bar`", true, "flushed"))]
#[case((Some(Normalize), Buf::Open, "bar`", false, "kept_buffering"))]
fn chunk_return_paths_record_the_field_set(
    #[case] (mode, buffer, text, hard_break, outcome): (
        Option<ContinuationMode>,
        Buf,
        &str,
        bool,
        &str,
    ),
) -> Result<(), String> {
    let before = mode.as_ref().map(label_of);
    let spans = capture_chunk(mode, buffer, text, hard_break);
    check_row(&spans, Boundary::Chunk, before, outcome)
}

#[rstest]
#[case((Normalize, Buf::Open, " more", "still_open"))]
#[case((Normalize, Buf::Deferred, "aaa `a", "closed_and_reopened"))]
#[case((Normalize, Buf::Open, "bar`", "ready_to_flush"))]
fn update_return_paths_record_the_field_set(
    #[case] (mode, buffer, chunk, outcome): (ContinuationMode, Buf, &str, &str),
) -> Result<(), String> {
    let before = label_of(&mode);
    let spans = capture_update(mode, buffer, chunk);
    check_row(&spans, Boundary::Update, Some(before), outcome)
}

#[rstest]
#[case(("`foo` `bar`", 6, 1, "already_closed"))]
#[case(("`foo` `bar", 6, 1, "still_deferring"))]
fn reopen_return_paths_record_the_field_set(
    #[case] (rest, split_at, new_len, outcome): (&str, usize, usize, &str),
) -> Result<(), String> {
    let before = label_of(&Normalize);
    let spans = capture_reopen(Normalize, rest, split_at, new_len);
    check_row(&spans, Boundary::Reopen, Some(before), outcome)
}

/// Captures the entry-mode label a continuation span records for `mode`.
fn entry_mode_label_recorded(mode: ContinuationMode) -> Result<String, String> {
    let spans = capture_chunk(Some(mode), Buf::Open, " more", false);
    let boundary = spans
        .iter()
        .find(|span| span.name == "apply_continuation_chunk")
        .ok_or("the apply_continuation_chunk span was not captured")?;
    boundary
        .text("transition.state.before")
        .map(str::to_owned)
        .ok_or_else(|| "the continuation span recorded no entry mode".to_owned())
}

#[rstest]
#[case::normalize(Normalize, "Normalize")]
#[case::tight(TightCodeSpan, "TightCodeSpan")]
#[case::verbatim(VerbatimFlush, "VerbatimFlush")]
fn entry_mode_is_recorded_under_the_variant_name(
    #[case] mode: ContinuationMode,
    #[case] expected: &str,
) -> Result<(), String> {
    let recorded = entry_mode_label_recorded(mode)?;
    assert_eq!(
        recorded, expected,
        "the continuation span must record the entry mode as its variant name"
    );
    Ok(())
}

#[test]
fn recorded_entry_mode_labels_differ() -> Result<(), String> {
    let labels = [Normalize, TightCodeSpan, VerbatimFlush]
        .into_iter()
        .map(entry_mode_label_recorded)
        .collect::<Result<BTreeSet<_>, _>>()?;
    assert_eq!(
        labels.len(),
        3,
        "the three modes must map to three distinct recorded labels"
    );
    Ok(())
}

/// Drives one mode-changing update and returns the entry mode it recorded.
///
/// The returned variant is named as a string so this helper's own projection
/// is independent of `outcome_label`.
fn entry_mode_recorded_after_update(
    entry: ContinuationMode,
    chunk: &str,
) -> Result<(&'static str, ContinuationMode, Option<String>), String> {
    let mut pending = pending_prefix(entry, "`foo", 80, Some(1));
    let (update, spans) = capturing(LevelFilter::TRACE, || {
        update_span_state(chunk, 0, &mut pending)
    });
    let variant = match update {
        SpanStateUpdate::StillOpen => "still_open",
        SpanStateUpdate::ClosedAndReopened { .. } => "closed_and_reopened",
        SpanStateUpdate::Flush => "ready_to_flush",
    };
    let boundary = spans
        .iter()
        .find(|span| span.name == "update_span_state")
        .ok_or("the update_span_state span was not captured")?;
    Ok((
        variant,
        pending.continuation_mode,
        boundary.text("transition.state.before").map(str::to_owned),
    ))
}

/// Both paths on which `update_span_state` changes the held mode must record
/// the mode held on entry, not the mode it leaves behind.
#[rstest]
#[case::word_after_closer("bar`baz", "ready_to_flush")]
#[case::still_open_split_reopen("`a`a", "still_open")]
fn update_fidelity_records_the_entry_mode(
    #[case] chunk: &str,
    #[case] expected: &str,
) -> Result<(), String> {
    let (variant, after, recorded) = entry_mode_recorded_after_update(Normalize, chunk)?;
    assert_eq!(
        variant, expected,
        "the {chunk:?} chunk must return the expected update variant"
    );
    assert_eq!(
        after, VerbatimFlush,
        "the {chunk:?} chunk must be one of the paths that changes the held mode"
    );
    assert_eq!(
        recorded.as_deref(),
        Some("Normalize"),
        "the {chunk:?} span must record the entry mode, not the VerbatimFlush left behind"
    );
    Ok(())
}
