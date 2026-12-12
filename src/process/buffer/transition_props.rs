//! Property tests for the transition observation model.
//!
//! Three invariants relate the captured observations to the buffer's state:
//! the top-level chain, the nesting of `flush` under a releasing parent, and
//! non-interference with the formatter's output. The sibling vocabulary test's
//! deterministic fixture reaches every driver-reachable outcome, so the
//! absence of a `prop_assume` filter here does not hide an unreachable branch.
//!
//! The generator builds 0 to 24 lines from a weighted alphabet of the line
//! classes the driver distinguishes: table rows, pipe-led and bare delimiters,
//! pipe continuations, blanks, prose, fence markers, block-prefixed pipe
//! lines, quoted pipe lines, and indented pipe lines. Inputs outside that
//! alphabet, such as HTML tables and front matter, rest on `mdtablefix`'s
//! existing suite rather than on these properties.

use proptest::prelude::*;
use tracing::level_filters::LevelFilter;

use super::{
    transition_capture::{CapturedSpan, capturing, observe},
    transition_tests::owned,
};
use crate::process::{Options, process_stream_opts};

/// Strategy for one line class the buffer distinguishes.
fn line_strategy() -> impl Strategy<Value = &'static str> {
    prop_oneof![
        6 => Just("| a | b |"),
        3 => Just("| --- | --- |"),
        2 => Just("--- |"),
        2 => Just("c | d"),
        3 => Just(""),
        3 => Just("prose words"),
        1 => Just("```"),
        1 => Just("- item | value"),
        1 => Just("> | quoted | row |"),
        1 => Just("    | indented | code |"),
    ]
}

/// Strategy for a document of 0 to 24 generated lines.
fn document_strategy() -> impl Strategy<Value = Vec<&'static str>> {
    prop::collection::vec(line_strategy(), 0..=24)
}

/// The mode the buffer holds after one top-level observation.
fn next_state(span: &CapturedSpan) -> Option<&str> {
    match (span.name.as_str(), span.text("transition.outcome")) {
        ("handle_table_line", Some("buffered")) => Some("Table"),
        ("handle_fence_line", Some("declined")) => span.text("transition.state.before"),
        ("handle_table_line" | "handle_fence_line" | "flush", Some(_)) => Some("Text"),
        _ => None,
    }
}

/// Returns whether a parent satisfies the nesting contract.
fn is_releasing_parent(parent: &CapturedSpan) -> bool {
    match (parent.name.as_str(), parent.text("transition.outcome")) {
        ("handle_table_line", Some(outcome)) => outcome.starts_with("released_"),
        ("handle_fence_line", Some("emitted")) => true,
        _ => false,
    }
}

proptest! {
    #[test]
    fn top_level_observations_follow_the_state_chain(lines in document_strategy()) {
        let spans = observe(&owned(&lines));
        let top = spans
            .iter()
            .filter(|span| span.is_transition() && span.parent.is_none())
            .collect::<Vec<_>>();
        if let Some(first) = top.first() {
            prop_assert_eq!(
                first.text("transition.state.before"),
                Some("Text"),
                "the first top-level observation must start in Text"
            );
        }
        for pair in top.windows(2) {
            let [previous, next] = pair else { continue };
            prop_assert_eq!(
                next.text("transition.state.before"),
                next_state(previous),
                "the observation after {} {} must start in the state the previous call left",
                previous.name,
                previous.text("transition.outcome").unwrap_or("missing")
            );
        }
    }

    #[test]
    fn nested_observations_belong_to_a_releasing_parent(lines in document_strategy()) {
        let spans = observe(&owned(&lines));
        let transitions = spans
            .iter()
            .filter(|span| span.is_transition())
            .collect::<Vec<_>>();
        for span in &transitions {
            let Some(parent_id) = span.parent else { continue };
            let parent = transitions.iter().find(|candidate| candidate.id == parent_id);
            prop_assert!(
                parent.is_some(),
                "the nested {} span must have a captured parent",
                span.name
            );
            let Some(parent) = parent else { continue };
            prop_assert_eq!(
                parent.text("transition.state.before"),
                span.text("transition.state.before"),
                "a nested flush must observe the same entry mode as its parent"
            );
            prop_assert!(
                is_releasing_parent(parent),
                "the parent {} must record a releasing outcome, not {:?}",
                parent.name,
                parent.text("transition.outcome")
            );
        }
    }

    #[test]
    fn observation_does_not_change_the_output(lines in document_strategy()) {
        let input = owned(&lines);
        tracing::callsite::rebuild_interest_cache();
        let bare = process_stream_opts(&input, Options::default());
        let (captured, spans) = capturing(LevelFilter::TRACE, || {
            process_stream_opts(&input, Options::default())
        });
        let (debugged, _) = capturing(LevelFilter::DEBUG, || {
            process_stream_opts(&input, Options::default())
        });
        prop_assert_eq!(
            &bare,
            &captured,
            "a trace-level capture subscriber must not change the output"
        );
        prop_assert_eq!(
            &bare,
            &debugged,
            "a debug-level subscriber must not change the output"
        );
        if !lines.is_empty() {
            prop_assert!(
                spans.iter().any(CapturedSpan::is_transition),
                "a non-empty document must create at least one transition span"
            );
        }
    }
}
