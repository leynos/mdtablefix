//! Shared decisions for numeric footnote assignment and row protection.
//!
//! The native renumbering adapter calls these small functions while the Verus
//! harness includes the same bodies as `production_footnotes`. Keeping label
//! reuse, ordering ties and protected-row decisions here lets proof contracts
//! describe the scalar decisions used by production.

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

#[cfg(test)]
mod tests {
    //! Exercise executable scalar contracts alongside their Verus models.
    use super::{label, order_key, protected_row};

    #[test]
    fn assignment_reuses_the_existing_rank() {
        assert_eq!(label(Some(2), 9), 2, "first assignment must win");
        assert_eq!(label(None, 9), 9, "unseen labels use the next rank");
    }

    #[test]
    fn source_order_breaks_settled_label_ties() {
        assert!(
            order_key(2, 8) < order_key(2, 9),
            "ties preserve source order"
        );
        assert!(
            order_key(1, 9) < order_key(2, 0),
            "settled rank precedes source order"
        );
    }

    #[rstest::rstest]
    #[case(true, false, false, true)]
    #[case(false, true, false, true)]
    #[case(false, false, true, true)]
    #[case(false, false, false, false)]
    fn protected_rows_include_closing_markers(
        #[case] marker: bool,
        #[case] fenced: bool,
        #[case] definition: bool,
        #[case] expected: bool,
    ) {
        assert_eq!(
            protected_row(marker, fenced, definition),
            expected,
            "marker, content and definition protection must compose"
        );
    }
}
