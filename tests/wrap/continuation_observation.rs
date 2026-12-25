//! Scenario bindings for the public non-interference scenario of
//! `continuation_transition_fields.feature`.
//!
//! The third scenario reads only the public `wrap_text` boundary, so it is
//! bound here under `tests/`. The first two read the crate-private capture
//! subscriber and are bound in-crate in `src/wrap/continuation_transition_bdd.rs`.
//! Both this crate and that module `include_str!` the feature file so an edit
//! to the feature recompiles the bindings.

use mdtablefix::wrap::wrap_text;
use rstest_bdd_macros::{given, then, when};
use tracing::{
    Dispatch,
    Metadata,
    Subscriber,
    dispatcher::with_default as with_dispatch,
    level_filters::LevelFilter,
    span::{Attributes, Id, Record},
    subscriber::with_default,
};

/// The state the scenario accumulates: the wrapped lines, with and without a
/// subscriber installed.
#[derive(Default)]
pub struct ObservationState {
    /// The source document the scenario wraps.
    lines: Vec<String>,
    /// The lines produced with no subscriber installed.
    unobserved: Vec<String>,
    /// The lines produced with a subscriber installed.
    observed: Vec<String>,
}

/// A subscriber that admits every span and event, so observing is live.
struct EnablingSubscriber;

impl Subscriber for EnablingSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool { *metadata.level() <= LevelFilter::TRACE }

    fn new_span(&self, _attributes: &Attributes<'_>) -> Id { Id::from_u64(1) }

    fn record(&self, _span: &Id, _values: &Record<'_>) {}

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, _event: &tracing::Event<'_>) {}

    fn enter(&self, _span: &Id) {}

    fn exit(&self, _span: &Id) {}
}

#[given("a document with a code span that crosses three source lines")]
fn three_line_span(state: &mut ObservationState) {
    state.lines = [
        "- [x] Run `cargo test",
        "  --workspace",
        "  --all-targets` now",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect();
}

#[when("it is wrapped with and without a subscriber installed")]
fn wrap_with_and_without(state: &mut ObservationState) {
    state.unobserved = with_dispatch(&Dispatch::none(), || wrap_text(&state.lines, 80));
    state.observed = with_default(EnablingSubscriber, || wrap_text(&state.lines, 80));
}

#[then("both runs produce the same lines")]
fn same_lines(state: &ObservationState) {
    assert!(
        !state.unobserved.is_empty(),
        "the wrapped output must not be empty"
    );
    assert_eq!(
        state.unobserved, state.observed,
        "installing a subscriber must not change the wrapped lines"
    );
}

const _: &str = include_str!("../features/continuation_transition_fields.feature");

#[test_macros::allow_fixture_expansion_lints]
#[rstest::fixture]
fn state() -> ObservationState { ObservationState::default() }

#[rstest_bdd_macros::scenario(
    path = "tests/features/continuation_transition_fields.feature",
    name = "Observation does not change the formatted output"
)]
fn observation_does_not_change_output(#[from(state)] _state: ObservationState) {}
