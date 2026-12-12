//! Table and snapshot tests for the `ProcessBuffer` transition spans.
//!
//! Every return site in `handle_table_line`, `handle_fence_line`, and `flush`
//! declares the four contracted fields and records the site's outcome. The
//! table asserts the full field set per site, the vocabulary test proves the
//! label set is closed and exercised, and the snapshot records one
//! deterministic observation sequence for the validation note's diagnostic
//! questions.
//!
//! `flush`'s `verbatim` arm is reachable only by setting private fields: a line
//! enters `buf` only while the mode is, or becomes, table mode, so the driver
//! never flushes a non-empty buffer in text mode. The row and the vocabulary
//! test say so rather than pretending the driver can reach it.

use std::collections::{BTreeMap, BTreeSet};

use googletest::prelude::{assert_that, eq, ne};
use pretty_assertions::assert_eq;
use rstest::rstest;
use statelet::StateName;
use tracing::level_filters::LevelFilter;

use super::{
    BufferMode,
    ProcessBuffer,
    transition_capture::{CapturedSpan, Via, capturing, deterministic_document, observe},
};

/// The four fields every transition boundary declares.
const CONTRACTED_FIELDS: [&str; 4] = [
    "transition.name",
    "transition.state.before",
    "transition.event",
    "transition.outcome",
];

/// The three lines of a valid table.
const VALID_TABLE: [&str; 3] = ["| a | b |", "| --- | --- |", "| 1 | 2 |"];

/// The lines that reach `flush`'s verbatim arm.
const VERBATIM_LINES: [&str; 2] = ["plain text", "more text"];

/// An empty pending buffer.
const EMPTY_LINES: [&str; 0] = [];

/// One single-cell pipe row, which is structurally insufficient.
const SINGLE_ROW: [&str; 1] = ["| a |"];

/// A boundary call the table drives directly.
#[derive(Clone, Copy)]
enum Call {
    /// One line through `handle_table_line`: the starting mode and the line.
    TableLine(BufferMode, &'static str),
    /// One line through `handle_fence_line`: mode, line, and marker flag.
    FenceLine(BufferMode, &'static str, bool),
    /// One direct `flush` call: the starting mode and the pending lines.
    Flush(BufferMode, &'static [&'static str]),
}

impl Call {
    /// The boundary span's name.
    fn span_name(self) -> &'static str {
        match self {
            Self::TableLine(..) => "handle_table_line",
            Self::FenceLine(..) => "handle_fence_line",
            Self::Flush(..) => "flush",
        }
    }

    /// The event label the boundary must record.
    fn event(self) -> &'static str {
        match self {
            Self::TableLine(..) => "table_line",
            Self::FenceLine(_, _, true) => "fence_marker",
            Self::FenceLine(..) => "other_line",
            Self::Flush(..) => "flush_requested",
        }
    }

    /// The mode the buffer starts in.
    fn mode(self) -> BufferMode {
        match self {
            Self::TableLine(mode, _) | Self::FenceLine(mode, ..) | Self::Flush(mode, _) => mode,
        }
    }
}

/// Owns a list of static lines.
pub(super) fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).to_owned()).collect()
}

/// Builds the buffer a row starts from.
fn prepare(call: Call) -> ProcessBuffer {
    let buf = match call {
        Call::Flush(_, buf) => owned(buf),
        Call::TableLine(BufferMode::Table, _) | Call::FenceLine(BufferMode::Table, ..) => {
            owned(&VALID_TABLE)
        }
        _ => Vec::new(),
    };
    ProcessBuffer {
        out: Vec::new(),
        table_lines: Vec::new(),
        buf,
        mode: call.mode(),
        ellipsis: false,
        code_emphasis: false,
    }
}

/// Calls the row's boundary with its line.
fn invoke(call: Call, buffer: &mut ProcessBuffer) {
    match call {
        Call::TableLine(_, line) => drop(buffer.handle_table_line(line.to_owned())),
        Call::FenceLine(_, line, is_marker) => {
            let _ = buffer.handle_fence_line(line, is_marker);
        }
        Call::Flush(..) => buffer.flush(),
    }
}

/// Checks one row's boundary span against the four contracted fields.
fn check_row(call: Call, before: &str, outcome: &str, flushes: usize) -> Result<(), String> {
    let mut buffer = prepare(call);
    let ((), spans) = capturing(LevelFilter::TRACE, || invoke(call, &mut buffer));
    let transitions = spans
        .iter()
        .filter(|span| span.is_transition())
        .collect::<Vec<_>>();
    let name = call.span_name();
    let boundary = transitions
        .iter()
        .copied()
        .find(|span| span.name == name)
        .ok_or_else(|| format!("the {name} row for outcome {outcome} captured no boundary span"))?;
    let boundary_count = transitions.iter().filter(|span| span.name == name).count();
    assert_eq!(
        boundary_count, 1,
        "the {name} row for outcome {outcome} must capture exactly one {name} span"
    );
    let flush_count = transitions
        .iter()
        .filter(|span| span.name == "flush")
        .count();
    assert_eq!(
        flush_count, flushes,
        "the {name} row for outcome {outcome} must capture {flushes} flush spans"
    );

    for (field, expected) in [
        ("transition.name", Some(name)),
        ("transition.state.before", Some(before)),
        ("transition.event", Some(call.event())),
        ("transition.outcome", Some(outcome)),
    ] {
        assert_eq!(
            boundary.text(field),
            expected,
            "the {name} span for outcome {outcome} must record {field} as {expected:?}"
        );
    }
    for field in CONTRACTED_FIELDS {
        let value = boundary
            .value(field)
            .ok_or_else(|| format!("the {name} span for outcome {outcome} recorded no {field}"))?;
        assert_eq!(
            value.via,
            Via::Str,
            "the {field} value on the {name} span must arrive as a string, not Debug output"
        );
    }
    let declared = CONTRACTED_FIELDS.map(str::to_owned).to_vec();
    assert_eq!(
        boundary.declared, declared,
        "the {name} span for outcome {outcome} must declare exactly the four contracted fields"
    );
    assert!(
        !boundary.declares("transition.error"),
        "the {name} boundary is infallible and must not declare transition.error"
    );
    Ok(())
}

#[rstest]
#[case::opens_from_text(Call::TableLine(BufferMode::Text, "| a | b |"), "Text", "buffered", 0)]
#[case::opens_from_table(
    Call::TableLine(BufferMode::Table, "| a | b |"),
    "Table",
    "buffered",
    0
)]
#[case::passes_without_a_run(Call::TableLine(BufferMode::Text, "prose words"), "Text", "passed", 0)]
#[case::releases_on_blank(Call::TableLine(BufferMode::Table, ""), "Table", "released_blank", 1)]
#[case::releases_on_block(
    Call::TableLine(BufferMode::Table, "- item | value"),
    "Table",
    "released_block",
    1
)]
#[case::releases_on_indent(
    Call::TableLine(BufferMode::Table, "    | indented | code |"),
    "Table",
    "released_indented",
    1
)]
#[case::buffers_a_continuation(Call::TableLine(BufferMode::Table, "c | d"), "Table", "buffered", 0)]
#[case::releases_other_text(
    Call::TableLine(BufferMode::Table, "plain words"),
    "Table",
    "released_other",
    1
)]
#[case::fence_declines(
    Call::FenceLine(BufferMode::Text, "prose words", false),
    "Text",
    "declined",
    0
)]
#[case::fence_emits(Call::FenceLine(BufferMode::Table, "```", true), "Table", "emitted", 1)]
#[case::flush_verbatim(Call::Flush(BufferMode::Text, &VERBATIM_LINES), "Text", "verbatim", 1)]
#[case::flush_rejects(Call::Flush(BufferMode::Table, &SINGLE_ROW), "Table", "rejected", 1)]
#[case::flush_reflows(Call::Flush(BufferMode::Table, &VALID_TABLE), "Table", "reflowed", 1)]
#[case::flush_empty(Call::Flush(BufferMode::Text, &EMPTY_LINES), "Text", "empty", 1)]
fn each_return_site_records_the_field_set(
    #[case] call: Call,
    #[case] before: &str,
    #[case] outcome: &str,
    #[case] flushes: usize,
) -> Result<(), String> {
    check_row(call, before, outcome, flushes)
}

#[rstest]
#[case::text(BufferMode::Text, "Text")]
#[case::table(BufferMode::Table, "Table")]
fn mode_label_is_the_variant_name(#[case] mode: BufferMode, #[case] expected: &str) {
    assert_that!(
        mode.state_name(),
        eq(expected),
        "the mode's label must match its variant"
    );
}

#[test]
fn mode_labels_differ() {
    assert_that!(
        BufferMode::Text.state_name(),
        ne(BufferMode::Table.state_name()),
        "the two modes must not share a label"
    );
}

/// Renders each transition observation on its own line, indented by depth.
fn render_observations(spans: &[CapturedSpan]) -> String {
    let transitions = spans
        .iter()
        .filter(|span| span.is_transition())
        .collect::<Vec<_>>();
    transitions
        .iter()
        .map(|span| {
            format!(
                "{}{} event={} before={} outcome={}",
                "  ".repeat(depth(&transitions, span)),
                span.name,
                span.text("transition.event").unwrap_or("missing"),
                span.text("transition.state.before").unwrap_or("missing"),
                span.text("transition.outcome").unwrap_or("missing"),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Counts the transition ancestors of one observation.
fn depth(transitions: &[&CapturedSpan], span: &CapturedSpan) -> usize {
    let mut depth = 0;
    let mut current = span;
    while let Some(parent_id) = current.parent {
        let Some(parent) = transitions
            .iter()
            .find(|candidate| candidate.id == parent_id)
        else {
            break;
        };
        depth += 1;
        current = *parent;
    }
    depth
}

#[test]
fn deterministic_fixture_snapshots_one_observation_per_line() {
    let rendered = render_observations(&observe(&deterministic_document()));
    insta::with_settings!({prepend_module_to_snapshot => false}, {
        insta::assert_snapshot!("process-buffer-transition-sequence", rendered);
    });
}

/// The outcome labels `handle_table_line` may record.
const TABLE_VOCABULARY: [&str; 6] = [
    "buffered",
    "passed",
    "released_blank",
    "released_block",
    "released_indented",
    "released_other",
];

/// The outcome labels `handle_fence_line` may record.
const FENCE_VOCABULARY: [&str; 2] = ["declined", "emitted"];

/// The outcome labels `flush` may record.
const FLUSH_VOCABULARY: [&str; 4] = ["empty", "rejected", "reflowed", "verbatim"];

/// Builds a set from a vocabulary slice.
fn outcome_set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

/// Adds every transition outcome in `spans` to `observed`.
fn collect_outcomes(
    spans: &[CapturedSpan],
    observed: &mut BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    for span in spans.iter().filter(|span| span.is_transition()) {
        let outcome = span
            .text("transition.outcome")
            .ok_or_else(|| format!("the {} span recorded no outcome", span.name))?;
        observed
            .entry(span.name.clone())
            .or_default()
            .insert(outcome.to_owned());
    }
    Ok(())
}

#[test]
fn outcome_vocabulary_is_closed_and_exercised() -> Result<(), String> {
    let mut observed = BTreeMap::new();
    collect_outcomes(&observe(&deterministic_document()), &mut observed)?;
    assert_eq!(
        observed.get("flush").cloned().unwrap_or_default(),
        outcome_set(&["empty", "rejected", "reflowed"]),
        "the deterministic fixture must reach every driver-reachable flush outcome"
    );

    let call = Call::Flush(BufferMode::Text, &VERBATIM_LINES);
    let ((), direct) = capturing(LevelFilter::TRACE, || {
        let mut buffer = prepare(call);
        invoke(call, &mut buffer);
    });
    collect_outcomes(&direct, &mut observed)?;

    for (name, vocabulary) in [
        ("handle_table_line", &TABLE_VOCABULARY[..]),
        ("handle_fence_line", &FENCE_VOCABULARY[..]),
        ("flush", &FLUSH_VOCABULARY[..]),
    ] {
        assert_eq!(
            observed.get(name).cloned().unwrap_or_default(),
            outcome_set(vocabulary),
            "the recorded outcome vocabulary for {name} must equal its declared set"
        );
    }
    Ok(())
}
