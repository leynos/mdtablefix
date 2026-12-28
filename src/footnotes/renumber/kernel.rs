//! Numeric footnote decisions shared by the adapter and the proof harness.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

include!("../../verified_function_macros.rs");

verified_kernel_function! {
/// Reuse the first assignment. For example, label(Some(2), 4) still returns 2.
pub(super) fn label(existing: Option<usize>, next: usize) -> usize;
ensures(result => result == crate::footnote_spec::assigned(existing, next));
{
    existing.unwrap_or(next)
}
}

verified_kernel_function! {
/// Order by settled label, breaking ties by source row, e.g. (2, 8) before (2, 9).
pub(super) fn order_key(settled: usize, source: usize) -> (usize, usize);
ensures(result => result.0 == settled, result.1 == source);
{ (settled, source) }
}

verified_kernel_function! {
/// Skip prose rewriting on a literal or definition row, including a closing marker.
pub(super) fn protected_row(marker: bool, fenced: bool, definition: bool) -> bool;
ensures(result => result == (marker || fenced || definition));
{ marker || fenced || definition }
}
