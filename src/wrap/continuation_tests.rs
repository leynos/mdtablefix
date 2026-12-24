//! Unit tests for pending-prefix continuation decisions.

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

/// The three continuation boundaries the bare arm instruments.
const BARE_BOUNDARIES: [&str; 3] = [
    "apply_continuation_chunk",
    "update_span_state",
    "reopen_pending_span",
];

/// A document that reaches every continuation boundary.
///
/// The first line is long enough to defer with no open span, and the second
/// opens a new span midway through the chunk, which is the close-and-reopen
/// arm that calls `reopen_pending_span`.
fn boundary_document() -> Vec<String> {
    [
        "- item text that is long enough to wrap onto a tail line beyond width",
        "  aaa `a",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect()
}

/// Renders one bare-arm span as its name, mode, and delivery method.
fn render_bare_span(span: &crate::process::transition_capture::CapturedSpan) -> String {
    let mode = span.text("mode").unwrap_or("missing");
    let via = span
        .value("mode")
        .map_or("missing".to_owned(), |value| format!("{:?}", value.via));
    format!("{} mode={mode} via={via}", span.name)
}

/// The bare plain-`tracing` arm reports one `mode` field on each boundary.
#[test]
fn bare_arm_reports_one_mode_field_per_boundary() {
    use std::collections::BTreeSet;

    let (_, spans) = capture_wrap(&boundary_document(), 40);
    let boundaries = spans
        .iter()
        .filter(|span| BARE_BOUNDARIES.contains(&span.name.as_str()))
        .collect::<Vec<_>>();
    let names = boundaries
        .iter()
        .map(|span| span.name.as_str())
        .collect::<BTreeSet<_>>();
    let expected = BARE_BOUNDARIES.into_iter().collect::<BTreeSet<_>>();
    assert_eq!(
        names, expected,
        "the document must reach all three continuation boundaries"
    );
    for span in &boundaries {
        assert_eq!(
            span.declared,
            vec!["mode".to_owned()],
            "the {} bare span must declare only the mode field",
            span.name
        );
        assert_eq!(
            span.record_count("mode"),
            1,
            "the {} bare span must record mode exactly once",
            span.name
        );
    }
    let rendered = boundaries
        .iter()
        .map(|span| render_bare_span(span))
        .collect::<Vec<_>>()
        .join("\n");
    insta::with_settings!({prepend_module_to_snapshot => false}, {
        insta::assert_snapshot!("continuation-transition-sequence", rendered);
    });
}
