//! Benchmarks for the inline-wrapping observer boundary.
//!
//! These benchmarks protect the performance invariant introduced with the
//! observer/tracing adapter (see `docs/adrs/0015-observer-boundary-for-tracing.md`):
//! with tracing disabled, `TracingObserver` must perform no derived-payload
//! work, such as Unicode length counts.
//!
//! `tracing_observer_disabled` is not expected to match `observer_none`
//! exactly: it still pays a dynamic dispatch, an `Event` match, and one
//! `tracing::enabled!` check per event. The invariant is that this residual
//! overhead stays small and roughly constant per event instead of scaling with
//! token length, so treat the pair as a bounded-overhead check rather than an
//! equality check.
//!
//! Run with:
//!
//! ```sh
//! make bench
//! ```
//!
//! Use the Makefile target rather than invoking Cargo directly: it denies
//! warnings, so a warning introduced in the benchmark or in the
//! `bench-internals` shims fails the run instead of scrolling past.

use std::hint::black_box;

use criterion::Criterion;
use mdtablefix::{
    wrap::bench_internals::{
        BENCH_WIDTH,
        forward_span_count,
        indexed_span_count,
        large_inline_paragraph,
        realistic_markdown_document,
        wrap_with_tracing_observer,
        wrap_without_observer,
    },
    wrap_text,
};

/// Benchmarks the public `wrap_text` path over a large realistic document.
///
/// `wrap_text` always drives the wrapping pipeline through `TracingObserver`,
/// so this measures the library boundary with no subscriber installed.
fn bench_public_document(c: &mut Criterion) {
    let document = realistic_markdown_document();
    c.bench_function("wrap_text_realistic_document", |b| {
        b.iter(|| wrap_text(black_box(&document), black_box(BENCH_WIDTH)));
    });
}

/// Benchmarks the inline hot path with the observer disabled (`None`) and with
/// `TracingObserver` while no subscriber is installed.
fn bench_inline_observer_paths(c: &mut Criterion) {
    let paragraph = large_inline_paragraph();
    let mut group = c.benchmark_group("inline_wrapping");
    group.bench_function("observer_none", |b| {
        b.iter(|| wrap_without_observer(black_box(&paragraph), black_box(BENCH_WIDTH)));
    });
    group.bench_function("tracing_observer_disabled", |b| {
        b.iter(|| wrap_with_tracing_observer(black_box(&paragraph), black_box(BENCH_WIDTH)));
    });
    group.finish();
}

/// Runs every benchmark in this file.
///
/// The harness is written out rather than built with `criterion_group!` and
/// `criterion_main!` because those macros expand to an undocumented function,
/// which the workspace's denied `missing_docs` lint rejects.
fn main() {
    let mut criterion = Criterion::default().configure_from_args();
    bench_inline_search(&mut criterion);
    bench_public_document(&mut criterion);
    bench_inline_observer_paths(&mut criterion);
    criterion.final_summary();
}

/// Compare fresh forward scans and the per-line index on the same candidates.
fn bench_inline_search(c: &mut Criterion) {
    let mixed = (1..=128)
        .map(|width| "`".repeat(width))
        .collect::<Vec<_>>()
        .join("x");
    let mut group = c.benchmark_group("inline_search");
    for (case, text) in [
        ("short", "See `name` here.".to_owned()),
        ("prose", "Read `name` and [link](url). ".repeat(128)),
        ("long", format!("`{}`", "\\".repeat(16_384))),
        ("mixed", mixed),
    ] {
        assert_eq!(
            forward_span_count(&text),
            indexed_span_count(&text),
            "scanner mismatch on {case}"
        );
        group.bench_function(format!("forward/{case}"), |b| {
            b.iter(|| forward_span_count(black_box(&text)));
        });
        group.bench_function(format!("indexed/{case}"), |b| {
            b.iter(|| indexed_span_count(black_box(&text)));
        });
    }
    group.finish();
}
