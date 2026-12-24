//! A test-only subscriber that records transition-boundary spans.
//!
//! `tracing-test` captures formatted event lines, so it cannot show a span
//! that records no event, and it cannot tell a declared-but-unrecorded field
//! from one that was never declared. This module implements [`Subscriber`]
//! directly and keeps each span's name, declared fields, values, delivery
//! method, and parent, so the transition tests can assert on the structured
//! observation rather than on its rendering.
//!
//! It lives in `src/process/buffer/` and is test-only. A `#[cfg(test)]`
//! re-export from `crate::process` lets tests elsewhere in the crate reach it.
//! Statelet's own capture subscriber is documented as local too; neither is a
//! shared utility, and roadmap task 6.3.1 owns that extraction. The module's
//! line count is evidence for the validation note.
//!
//! Each field's record count is kept beside its value, because the value map is
//! keyed by field name and a second record of one field overwrites the first
//! without leaving a trace. A count of one on a boundary field is what proves
//! the boundary recorded its outcome exactly once.
//!
//! The subscriber is installed with [`tracing::subscriber::with_default`],
//! which scopes it to the calling thread, so the tests keep running in
//! parallel. [`capturing`] rebuilds the interest cache inside that scope,
//! because a call site first reached on a thread with no subscriber can be
//! cached as `never` for the life of the process.

use std::{
    collections::BTreeMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tracing::{
    Event,
    Metadata,
    Subscriber,
    field::Visit,
    level_filters::LevelFilter,
    span::{Attributes, Id, Record},
};
use tracing_core::span::Current;

use crate::process::{Options, process_stream_opts};

/// How a value reached the subscriber.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Via {
    /// Delivered through `Visit::record_str`.
    Str,
    /// Delivered through `Visit::record_debug`.
    Debug,
}

/// One recorded field value and how it arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CapturedValue {
    /// The recorded text.
    pub(crate) text: String,
    /// How `tracing` delivered the value.
    pub(crate) via: Via,
}

/// Everything the subscriber observed about one span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CapturedSpan {
    /// The creation-order identifier `tracing` assigned.
    pub(crate) id: u64,
    /// The span this one was created under, if any.
    pub(crate) parent: Option<u64>,
    /// The span's name, from its metadata.
    pub(crate) name: String,
    /// Every field the span declared, in metadata order.
    pub(crate) declared: Vec<String>,
    /// The values recorded on the span, keyed by field name.
    pub(crate) values: BTreeMap<String, CapturedValue>,
    /// How many times each field was recorded, keyed by field name.
    pub(crate) record_counts: BTreeMap<String, usize>,
}

impl CapturedSpan {
    /// The recorded value for `field`, or `None` when it was not recorded.
    #[must_use]
    pub(crate) fn value(&self, field: &str) -> Option<&CapturedValue> { self.values.get(field) }

    /// How many times the span recorded `field`; zero when never recorded.
    #[must_use]
    pub(crate) fn record_count(&self, field: &str) -> usize {
        self.record_counts.get(field).copied().unwrap_or(0)
    }

    /// The recorded text for `field`, or `None` when it was not recorded.
    #[must_use]
    pub(crate) fn text(&self, field: &str) -> Option<&str> {
        self.value(field).map(|value| value.text.as_str())
    }

    /// Whether the span declared `field`.
    #[must_use]
    pub(crate) fn declares(&self, field: &str) -> bool {
        self.declared.iter().any(|declared| declared == field)
    }

    /// Whether this span is a transition boundary span.
    #[must_use]
    pub(crate) fn is_transition(&self) -> bool { self.declares("transition.name") }
}

/// One span's live state inside the subscriber.
struct SpanState {
    /// The span's metadata, kept because `current_span` must return it.
    metadata: &'static Metadata<'static>,
    /// The span's name, copied so a capture does not need the metadata.
    name: String,
    /// The declared field names, in metadata order.
    declared: Vec<String>,
    /// The values recorded so far.
    values: BTreeMap<String, CapturedValue>,
    /// How many times each field has been recorded so far.
    counts: BTreeMap<String, usize>,
    /// The span this one was created under.
    parent: Option<u64>,
}

/// The mutable state one capture run accumulates.
#[derive(Default)]
struct Capture {
    /// Span state per identifier.
    spans: BTreeMap<u64, SpanState>,
    /// The stack of entered spans; the last entry is the current span.
    stack: Vec<Id>,
    /// The next identifier to hand out; zero is reserved by `tracing`.
    next_id: u64,
}

/// A subscriber that records spans and their field values in memory.
///
/// Cloning shares the same state, so [`capturing`] can install one handle in
/// the scoped dispatcher and read through another after the closure returns.
#[derive(Clone)]
pub(crate) struct CaptureSubscriber {
    /// Shared state, so `&self` methods can mutate it.
    state: Arc<Mutex<Capture>>,
    /// The maximum level this subscriber admits.
    max_level: LevelFilter,
}

impl CaptureSubscriber {
    /// Creates an empty subscriber admitting spans up to `max_level`.
    #[must_use]
    pub(crate) fn new(max_level: LevelFilter) -> Self {
        Self {
            state: Arc::new(Mutex::new(Capture {
                next_id: 1,
                ..Capture::default()
            })),
            max_level,
        }
    }

    /// Locks the shared state, recovering a poisoned lock.
    ///
    /// A panicking assertion in another test thread must not turn every later
    /// observation into a second panic that hides the first failure.
    fn state(&self) -> MutexGuard<'_, Capture> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Reports every span the run created, in creation order.
    fn spans(&self) -> Vec<CapturedSpan> {
        let state = self.state();
        state
            .spans
            .iter()
            .map(|(&id, span)| CapturedSpan {
                id,
                parent: span.parent,
                name: span.name.clone(),
                declared: span.declared.clone(),
                values: span.values.clone(),
                record_counts: span.counts.clone(),
            })
            .collect()
    }
}

/// Collects a span's field values and per-field record counts.
struct FieldVisitor<'a> {
    /// The map the visitor fills.
    values: &'a mut BTreeMap<String, CapturedValue>,
    /// The per-field record counts the visitor increments.
    counts: &'a mut BTreeMap<String, usize>,
}

impl FieldVisitor<'_> {
    /// Stores one recorded value and counts the record against its field.
    fn record(&mut self, field: &tracing::field::Field, value: CapturedValue) {
        let name = field.name().to_owned();
        *self.counts.entry(name.clone()).or_insert(0) += 1;
        self.values.insert(name, value);
    }
}

impl Visit for FieldVisitor<'_> {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        self.record(
            field,
            CapturedValue {
                text: value.to_owned(),
                via: Via::Str,
            },
        );
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        self.record(
            field,
            CapturedValue {
                text: format!("{value:?}"),
                via: Via::Debug,
            },
        );
    }
}

impl Subscriber for CaptureSubscriber {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool { self.max_level >= *metadata.level() }

    fn max_level_hint(&self) -> Option<LevelFilter> { Some(self.max_level) }

    fn new_span(&self, attributes: &Attributes<'_>) -> Id {
        let metadata = attributes.metadata();
        let mut values = BTreeMap::new();
        let mut counts = BTreeMap::new();
        attributes.record(&mut FieldVisitor {
            values: &mut values,
            counts: &mut counts,
        });

        let mut state = self.state();
        let id = state.next_id;
        state.next_id += 1;
        let parent = if let Some(parent) = attributes.parent() {
            Some(parent.into_u64())
        } else if attributes.is_contextual() {
            state.stack.last().map(Id::into_u64)
        } else {
            None
        };
        let declared = metadata
            .fields()
            .iter()
            .map(|field| field.name().to_owned())
            .collect();
        state.spans.insert(
            id,
            SpanState {
                metadata,
                name: metadata.name().to_owned(),
                declared,
                values,
                counts,
                parent,
            },
        );
        Id::from_u64(id)
    }

    fn record(&self, span: &Id, values: &Record<'_>) {
        let mut state = self.state();
        let Some(entry) = state.spans.get_mut(&span.into_u64()) else {
            return;
        };
        values.record(&mut FieldVisitor {
            values: &mut entry.values,
            counts: &mut entry.counts,
        });
    }

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, _event: &Event<'_>) {}

    fn enter(&self, span: &Id) { self.state().stack.push(span.clone()); }

    fn exit(&self, span: &Id) {
        let mut state = self.state();
        // Nested entries can repeat an identifier (A, B, A), and the span
        // being exited is the innermost one, so remove the last match.
        if let Some(position) = state.stack.iter().rposition(|entered| entered == span) {
            state.stack.remove(position);
        }
    }

    fn current_span(&self) -> Current {
        let state = self.state();
        state
            .stack
            .last()
            .and_then(|id| {
                let span = state.spans.get(&id.into_u64())?;
                Some(Current::new(id.clone(), span.metadata))
            })
            .unwrap_or_else(Current::none)
    }
}

/// Installs `tracing-test`'s process-global subscriber once.
///
/// A callsite's cached interest is process-wide, while [`capturing`] is
/// thread-local. Another test thread's interest-cache rebuild can therefore
/// cache a capture callsite as `never` in the middle of a capture. Installing
/// the same global subscriber `tracing-test` uses keeps every callsite
/// interested, and `tracing-test`'s own tests reuse the same `Once`, so this
/// neither replaces their subscriber nor installs a second one.
fn ensure_global_subscriber() {
    tracing_test::internal::INITIALIZED.call_once(|| {
        let writer = tracing_test::internal::MockWriter::new(tracing_test::internal::global_buf());
        let subscriber = tracing_test::internal::get_subscriber(writer, "trace");
        let _ = tracing::dispatcher::set_global_default(subscriber);
    });
}

/// A document that reaches every outcome the driver can reach.
///
/// The only outcome it does not reach is `flush`'s `verbatim` arm, which the
/// driver cannot reach; `transition_tests`' module documentation explains why.
pub(crate) fn deterministic_document() -> Vec<String> {
    [
        "| a | b |",
        "| --- | --- |",
        "| 1 | 2 |",
        "",
        "prose words",
        "| c |",
        "",
        "| e | f |",
        "| --- | --- |",
        "| 3 | 4 |",
        "- item | value",
        "| g | h |",
        "| --- | --- |",
        "| 5 | 6 |",
        "    | indented | code |",
        "| i | j |",
        "| --- | --- |",
        "| 7 | 8 |",
        "plain words",
        "| k | l |",
        "| --- | --- |",
        "c | d",
        "```",
        "| m | n |",
        "| --- | --- |",
        "| 9 | 0 |",
        "```",
    ]
    .iter()
    .map(|line| (*line).to_owned())
    .collect()
}

/// Runs a document through the public pipeline under a capturing subscriber.
pub(crate) fn observe(document: &[String]) -> Vec<CapturedSpan> {
    let ((), spans) = capturing(LevelFilter::TRACE, || {
        drop(process_stream_opts(document, Options::default()));
    });
    spans
}

/// Runs `body` under a fresh capture subscriber and returns its output and
/// every span it created.
#[must_use]
pub(crate) fn capturing<T>(
    max_level: LevelFilter,
    body: impl FnOnce() -> T,
) -> (T, Vec<CapturedSpan>) {
    ensure_global_subscriber();
    let subscriber = CaptureSubscriber::new(max_level);
    let output = tracing::subscriber::with_default(subscriber.clone(), || {
        // A callsite first reached on a thread with no subscriber can be
        // cached as `never`, so rebuild the cache inside the scoped dispatcher.
        tracing::callsite::rebuild_interest_cache();
        body()
    });
    (output, subscriber.spans())
}
