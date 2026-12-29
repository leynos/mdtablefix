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
        code_parentheses: crate::wrap::paragraph::code_parenthesis_depth(rest),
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

    assert!(
        should_emit_verbatim_for_width(text, &overflowing, width::joined_width),
        "the joined span exceeds 40 columns"
    );
    assert!(
        !should_emit_verbatim_for_width(text, &fitting, width::joined_width),
        "the joined span fits in 120 columns"
    );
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

#[rstest::rstest]
#[case(1)]
#[case(1024)]
fn only_a_closing_chunk_measures_accumulated_text(#[case] chunks: usize) {
    let mut state = state_with_pending(pending_prefix(ContinuationMode::Normalize, "`界", 5));
    let mut measured_bytes = 0;
    for _ in 0..chunks {
        let emit = should_emit_verbatim_for_width("界", &state, |text| {
            measured_bytes += text.iter().map(|part| part.len()).sum::<usize>();
            width::joined_width(text)
        });
        assert!(!emit, "an unfinished span must stay pending");
        if let Some(pending) = state.pending_prefix.as_mut() {
            pending.rest.push('界');
        }
    }
    assert_eq!(
        measured_bytes, 0,
        "unfinished chunks should require no width scans"
    );
    let emit = should_emit_verbatim_for_width("`", &state, |text| {
        measured_bytes += text.iter().map(|part| part.len()).sum::<usize>();
        width::joined_width(text)
    });
    assert!(
        emit,
        "two wide characters and both delimiters exceed five columns"
    );
    assert_eq!(
        measured_bytes,
        2 + (chunks + 1) * '界'.len_utf8(),
        "measure each byte once at closure"
    );
}

#[test]
fn tight_join_can_be_narrower_than_separately_measured_halves() {
    use unicode_width::UnicodeWidthStr;

    let rest = "`👩‍";
    let tail = "💻`";
    let actual = format!("{rest}{tail}").width();
    assert!(
        rest.width() + tail.width() > actual,
        "negative control needs a non-additive emoji seam"
    );
    let state = state_with_pending(pending_prefix(
        ContinuationMode::TightCodeSpan,
        rest,
        actual,
    ));
    assert!(
        !should_emit_verbatim_for_width(tail, &state, width::joined_width),
        "the single emoji fits exactly and must remain joined"
    );
}

proptest::proptest! {
    #[test]
    fn closing_width_matches_the_whole_emitted_candidate(
        body in proptest::collection::vec(
            proptest::sample::select(vec!["e", "\u{301}", "界", "👩", "\u{200d}", "💻", "[x](u)", "!"]),
            1..24,
        ),
        split in 0usize..24,
        tight in proptest::bool::ANY,
    ) {
        use unicode_width::UnicodeWidthStr;
        let (left, right) = body.split_at(split.min(body.len()));
        let rest = format!("`{}", left.concat());
        let tail = format!("{}`", right.concat());
        let spacer = if tight || right.is_empty() { "" } else { " " };
        let expected = format!("{rest}{spacer}{tail}").width();
        for limit in [expected - 1, expected, expected + 1] {
            let mode = if tight {
                ContinuationMode::TightCodeSpan
            } else {
                ContinuationMode::Normalize
            };
            let state = state_with_pending(pending_prefix(mode, &rest, limit));
            let verbatim = should_emit_verbatim_for_width(&tail, &state, width::joined_width);
            proptest::prop_assert_eq!(verbatim, expected > limit, "joined width at limit {}", limit);
        }
    }
}

/// Bound parenthesis scanning through the public normal-mode continuation path.
#[rstest::rstest]
#[case(128)]
#[case(2048)]
fn nested_parenthesis_continuations_keep_incremental_state(#[case] chunks: usize) {
    let mut lines = vec!["- `((".to_owned()];
    lines.extend(std::iter::repeat_n("  (".to_owned(), chunks));
    crate::wrap::paragraph::take_parenthesis_bytes();
    let output = crate::wrap::wrap_text(&lines, 80);
    let scanned = crate::wrap::paragraph::take_parenthesis_bytes();
    assert!(
        scanned >= chunks,
        "the fixture must exercise the parenthesis scanner"
    );
    assert!(
        scanned <= chunks * 2 + 8,
        "scan only appended payload, got {scanned} bytes for {chunks} chunks"
    );
    assert!(
        !output.is_empty(),
        "unfinished code must retain its source text"
    );
}

proptest::proptest! {
    #[test]
    fn public_continuations_fit_independently_measured_complete_candidate(
        chunks in proptest::collection::vec(
            proptest::collection::vec(
                proptest::sample::select(vec!["a", "e\u{301}", "界", "👩‍💻", "!"]), 1..8,
            ), 2..12,
        ),
    ) {
        use unicode_width::UnicodeWidthStr;
        let parts: Vec<String> = chunks.iter().map(|part| part.concat()).collect();
        let candidate = format!("- `{}`", parts.join(" "));
        let mut lines = vec![format!("- `{}", parts[0])];
        lines.extend(parts[1..parts.len()-1].iter().map(|part| format!("  {part}")));
        lines.push(format!("  {}`", parts[parts.len()-1]));
        for extra in [0, 1] {
            let output = crate::wrap::wrap_text(&lines, candidate.width() + extra);
            proptest::prop_assert_eq!(output, vec![candidate.clone()],
                "all continuation boundaries must fit the independently measured candidate");
        }
        let below = crate::wrap::wrap_text(&lines, candidate.width() - 1);
        let expected = vec![
            format!("- `{}", parts[..parts.len()-1].join(" ")),
            format!("  {}`", parts[parts.len()-1]),
        ];
        proptest::prop_assert_eq!(below, expected,
            "below-fit normal joins must emit the accumulated payload and closing source line");
    }
}

proptest::proptest! {
    #[test]
    fn public_tight_continuations_measure_split_unicode_sequences(
        chunks in proptest::collection::vec(
            proptest::collection::vec(
                proptest::sample::select(vec!["a", "e", "\u{301}", "界", "👩", "\u{200d}", "💻", "!"]),
                1..8,
            ), 2..12,
        ),
    ) {
        use unicode_width::UnicodeWidthStr;
        // Every case splits an emoji across three source boundaries. The
        // generated suffix also permits arbitrary combining and joiner seams.
        let mut parts = vec!["👩".to_owned(), "\u{200d}".to_owned(), "💻".to_owned()];
        parts.extend(chunks.iter().map(|part| part.concat()));
        let payload = parts.concat();
        let candidate = format!("- `{payload}`");
        let mut lines = vec!["- `".to_owned()];
        lines.extend(parts.iter().map(|part| format!("  {part}")));
        lines.push("  `".to_owned());
        proptest::prop_assert!(parts.len() >= 5, "exercise multiple payload boundaries");
        proptest::prop_assert!("👩\u{200d}💻".width() < "👩".width() + "💻".width(),
            "the required split emoji must make summed widths disagree");
        for extra in [0, 1] {
            let output = crate::wrap::wrap_text(&lines, candidate.width() + extra);
            proptest::prop_assert_eq!(output, vec![candidate.clone()],
                "tight seams must fit according to the whole emitted string");
        }
        let below = crate::wrap::wrap_text(&lines, candidate.width() - 1);
        proptest::prop_assert_eq!(below, vec![format!("- `{payload}"), "  `".to_owned()],
            "below-fit tight joins must retain the separate closing source line");
    }
}
