//! Property tests and the observation snapshot for the continuation spans.
//!
//! Two properties relate the captured observations to the wrapper's output:
//! every recorded outcome is a member of its boundary's closed label set, and a
//! subscriber never changes the wrapped lines. The generators build documents
//! from a weighted alphabet of continuation line classes and a generated wrap
//! width, so the open-ended input space is exercised rather than a fixture.
//!
//! Because `proptest` has no built-in classification, a companion test runs the
//! same strategy through a manual `TestRunner`, counts how many cases reached
//! each outcome and each boundary, and fails if any count is zero. The snapshot
//! records one deterministic observation sequence, and its semantic assertions
//! require every boundary and update outcome to be present so a truncated
//! snapshot cannot pass.

use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

use pretty_assertions::assert_eq;
use proptest::{
    prelude::*,
    test_runner::{Config, RngSeed, TestRunner},
};
use tracing::{
    Dispatch,
    dispatcher::with_default as with_dispatch,
    level_filters::LevelFilter,
    subscriber::{NoSubscriber, with_default},
};

use super::{SpanStateUpdate, span_state::outcome_label};
use crate::process::transition_capture::{CapturedSpan, capturing};

/// The outcome labels `apply_continuation_chunk` may record.
const CHUNK_VOCABULARY: [&str; 6] = [
    "emitted_verbatim",
    "no_pending_prefix",
    "empty_chunk",
    "kept_buffering",
    "split",
    "flushed",
];

/// The outcome labels `update_span_state` may record.
const UPDATE_VOCABULARY: [&str; 3] = ["still_open", "closed_and_reopened", "ready_to_flush"];

/// The outcome labels `reopen_pending_span` may record.
const REOPEN_VOCABULARY: [&str; 2] = ["already_closed", "still_deferring"];

/// The closed label set for each boundary, as the contract states it.
fn vocabulary(name: &str) -> Option<&'static [&'static str]> {
    match name {
        "apply_continuation_chunk" => Some(&CHUNK_VOCABULARY[..]),
        "update_span_state" => Some(&UPDATE_VOCABULARY[..]),
        "reopen_pending_span" => Some(&REOPEN_VOCABULARY[..]),
        _ => None,
    }
}

/// One constructed source line the wrapper's continuation path distinguishes.
fn line_strategy() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        4 => Just("- [x] Run `"),
        4 => Just("- [x] Run `code"),
        4 => Just("  continued without closing"),
        3 => Just("  closes` with words"),
        3 => Just("  closes`word"),
        3 => Just("  close` and `reopened"),
        3 => Just("- item text that is long enough to wrap onto a tail line beyond width"),
        3 => Just("  aaa `a"),
        2 => Just("  this continuation line is much wider than any wrap width `"),
        2 => Just("  plain continuation prose"),
        2 => Just("  `"),
    ]
}

/// Strategy for a document of 0 to 8 generated lines.
fn document_strategy() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(line_strategy(), 0..=8)
}

/// Strategy for a wrap width a continuation can exceed.
fn width_strategy() -> impl Strategy<Value = usize> { 20usize..=80 }

/// The strategy for one generated document and width.
fn case_strategy() -> impl Strategy<Value = (Vec<&'static str>, usize)> {
    (document_strategy(), width_strategy())
}

/// Owns the generated lines as owned `String`s.
fn owned(lines: &[&str]) -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() }

/// The boundary names the continuation path instruments.
const BOUNDARIES: [&str; 3] = [
    "apply_continuation_chunk",
    "update_span_state",
    "reopen_pending_span",
];

/// Checks that every transition span recorded an outcome in its boundary's
/// closed label set.
fn check_vocabulary(spans: &[CapturedSpan]) -> Result<(), String> {
    for span in spans.iter().filter(|span| span.is_transition()) {
        let Some(allowed) = vocabulary(span.name.as_str()) else {
            return Err(format!("{} is not a continuation boundary", span.name));
        };
        let outcome = span
            .text("transition.outcome")
            .ok_or_else(|| format!("the {} span recorded no outcome", span.name))?;
        if !allowed.contains(&outcome) {
            return Err(format!(
                "the {} span recorded outcome {outcome:?}, not in {allowed:?}",
                span.name
            ));
        }
    }
    Ok(())
}

/// A subscriber that enables every callsite but admits no inner span.
///
/// It represents a filter that keeps the outer boundary and drops the inner
/// spans; non-interference must hold for it as for the capture subscriber.
struct OuterOnlySubscriber;

impl tracing::Subscriber for OuterOnlySubscriber {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.name() == "apply_continuation_chunk"
    }

    fn new_span(&self, attributes: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        tracing::span::Id::from_u64(attributes.metadata().name().len() as u64 + 1)
    }

    fn record(&self, _span: &tracing::span::Id, _values: &tracing::span::Record<'_>) {}

    fn record_follows_from(&self, _span: &tracing::span::Id, _follows: &tracing::span::Id) {}

    fn event(&self, _event: &tracing::Event<'_>) {}

    fn enter(&self, _span: &tracing::span::Id) {}

    fn exit(&self, _span: &tracing::span::Id) {}
}

/// The output `wrap_text` produces under a subscriber, and the spans captured.
fn captured_output(document: &[String], width: usize) -> (Vec<String>, Vec<CapturedSpan>) {
    capturing(LevelFilter::TRACE, || {
        crate::wrap::wrap_text(document, width)
    })
}

/// The output `wrap_text` produces under an explicit `Dispatch::none()`.
fn unobserved_output(document: &[String], width: usize) -> Vec<String> {
    with_dispatch(&Dispatch::none(), || {
        crate::wrap::wrap_text(document, width)
    })
}

proptest! {
    #[test]
    fn recorded_outcomes_stay_in_the_closed_vocabulary((lines, width) in case_strategy()) {
        let (_, spans) = captured_output(&owned(&lines), width);
        if let Err(message) = check_vocabulary(&spans) {
            prop_assert!(false, "{message}");
        }
    }

    #[test]
    fn observation_does_not_change_the_output((lines, width) in case_strategy()) {
        let input = owned(&lines);
        let bare = unobserved_output(&input, width);
        let (captured, _spans) = captured_output(&input, width);
        prop_assert_eq!(
            &bare,
            &captured,
            "a trace-level capture subscriber must not change the output"
        );
        let filtered = with_default(OuterOnlySubscriber, || crate::wrap::wrap_text(&input, width));
        prop_assert_eq!(
            &bare,
            &filtered,
            "a subscriber that drops the inner spans must not change the output"
        );
        let none = with_default(NoSubscriber::default(), || crate::wrap::wrap_text(&input, width));
        prop_assert_eq!(
            &bare,
            &none,
            "a NoSubscriber must not change the output"
        );
    }
}

/// Maps an update outcome label to its counted key.
fn update_count_key(label: &str) -> &'static str {
    match label {
        "still_open" => "update:still_open",
        "closed_and_reopened" => "update:closed_and_reopened",
        "ready_to_flush" => "update:ready_to_flush",
        _ => "update:unknown",
    }
}

/// Counts the transitions one captured run contributes to `counts`.
fn record_counts(spans: &[CapturedSpan], counts: &mut BTreeMap<&'static str, usize>) {
    for span in spans.iter().filter(|span| span.is_transition()) {
        if let Some(name) = BOUNDARIES.iter().find(|name| **name == span.name) {
            *counts.entry(name).or_insert(0) += 1;
        }
        if span.name == "update_span_state"
            && let Some(outcome) = span.text("transition.outcome")
        {
            *counts.entry(update_count_key(outcome)).or_insert(0) += 1;
        }
    }
}

/// Runs the same strategy through a manual runner and requires every boundary,
/// every update outcome, and the width-triggered exit to have been reached.
#[test]
fn generated_cases_reach_every_boundary_and_update_outcome() {
    let mut runner = TestRunner::new(Config {
        cases: 512,
        rng_seed: RngSeed::Fixed(0x5eed_2222),
        ..Config::default()
    });
    let counts: RefCell<BTreeMap<&'static str, usize>> = RefCell::new(BTreeMap::new());
    let saw_verbatim = std::cell::Cell::new(false);
    runner
        .run(&case_strategy(), |(lines, width)| {
            let (_, spans) = captured_output(&owned(&lines), width);
            record_counts(&spans, &mut counts.borrow_mut());
            if spans.iter().any(|span| {
                span.name == "apply_continuation_chunk"
                    && span.text("transition.outcome") == Some("emitted_verbatim")
            }) {
                saw_verbatim.set(true);
            }
            Ok(())
        })
        .expect("the classification run must not fail");
    let counts = counts.into_inner();
    for key in [
        "apply_continuation_chunk",
        "update_span_state",
        "update:still_open",
        "update:closed_and_reopened",
        "update:ready_to_flush",
    ] {
        assert!(
            counts.get(key).copied().unwrap_or(0) > 0,
            "no generated case reached {key}; counts were {counts:?}"
        );
    }
    assert!(
        saw_verbatim.get(),
        "no generated case reached the width-triggered verbatim exit; counts were {counts:?}"
    );
}

/// The label each `SpanStateUpdate` variant projects to, as the contract states
/// it independently of the projection function.
const UPDATE_LABELS: [(SpanStateUpdate, &str); 3] = [
    (SpanStateUpdate::StillOpen, "still_open"),
    (
        SpanStateUpdate::ClosedAndReopened {
            split_at: 0,
            new_len: 1,
        },
        "closed_and_reopened",
    ),
    (SpanStateUpdate::Flush, "ready_to_flush"),
];

#[test]
fn outcome_projection_is_total_and_injective() {
    let labels = UPDATE_LABELS
        .iter()
        .enumerate()
        .map(|(index, (update, expected))| {
            let label = outcome_label(update);
            assert_eq!(
                label, *expected,
                "the projection must map variant {index} to its documented label"
            );
            label
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        labels.len(),
        3,
        "the three update variants must map to three distinct labels"
    );
}

#[test]
fn update_outcome_labels_match_the_vocabulary() {
    for (index, (update, expected)) in UPDATE_LABELS.iter().enumerate() {
        let label = outcome_label(update);
        assert_eq!(
            label, *expected,
            "the projection must map variant {index} to {expected}"
        );
        assert!(
            UPDATE_VOCABULARY.contains(&label),
            "the projected label {label} must be in the update vocabulary"
        );
    }
}

/// A document that reaches every continuation boundary and every
/// `SpanStateUpdate` outcome in one deterministic run.
fn deterministic_document() -> Vec<String> {
    [
        "- [x] Run `a",
        "  b",
        "  c` now",
        "- [x] Run `foo",
        "  bar`  ",
        "- item text that is long enough to wrap onto a tail line beyond width",
        "  aaa `a",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect()
}

/// Counts how many transition ancestors `span` has within `transitions`.
fn transition_depth(transitions: &[&CapturedSpan], span: &CapturedSpan) -> usize {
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

/// Renders one transition observation per line, indented by span depth.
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
                "  ".repeat(transition_depth(&transitions, span)),
                span.name,
                span.text("transition.event").unwrap_or("missing"),
                span.text("transition.state.before").unwrap_or("missing"),
                span.text("transition.outcome").unwrap_or("missing"),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn deterministic_fixture_snapshots_one_observation_per_line() {
    let document = deterministic_document();
    let (_, spans) = captured_output(&document, 40);
    let transitions = spans
        .iter()
        .filter(|span| span.is_transition())
        .collect::<Vec<_>>();
    for name in BOUNDARIES {
        assert!(
            transitions.iter().any(|span| span.name == name),
            "the deterministic fixture must reach the {name} boundary"
        );
    }
    for outcome in UPDATE_VOCABULARY {
        assert!(
            transitions.iter().any(|span| {
                span.name == "update_span_state" && span.text("transition.outcome") == Some(outcome)
            }),
            "the deterministic fixture must record the {outcome} update outcome"
        );
    }
    let rendered = render_observations(&spans);
    insta::with_settings!({prepend_module_to_snapshot => false}, {
        insta::assert_snapshot!("continuation-transition-sequence", rendered);
    });
}
