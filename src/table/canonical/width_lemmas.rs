//! Proves that column widths describe escaped, emitted cell text.
//!
//! The lemmas characterize `model::widths` as the maximum whole-string width
//! of each escaped payload, subject to the separator minimum. The round-trip
//! theorem uses this bound to show that parsing removes renderer padding
//! without changing payloads.
use vstd::prelude::*;

use super::{model::*, text_spec::*};
verus! {

broadcast use vstd::seq::group_seq_axioms;

/// Establishes the maximum-width contract for one column.
///
/// Requires a non-negative column index present in every row. The result is
/// at least the separator minimum of three, bounds each escaped cell width,
/// and is either that minimum or a width attained by a row. Empty input yields
/// the minimum.
pub proof fn lemma_width_maximum(rows: Seq<Seq<Seq<char>>>, column: int)
    requires
        0 <= column,
        forall|r: int| 0 <= r < rows.len() ==> column < (#[trigger] rows[r]).len(),
    ensures
        widest(rows, column) >= 3,
        forall|r: int|
            0 <= r < rows.len() ==> width(escape(rows[r][column])) <= widest(rows, column),
        widest(rows, column) == 3 || exists|r: int|
            0 <= r < rows.len() && widest(rows, column) == width(escape(rows[r][column])),
    decreases rows.len(),
{
    if rows.len() > 0 {
        assert forall|r: int| 0 <= r < rows.drop_first().len() implies column < (
        #[trigger] rows.drop_first()[r]).len() by {
            assert(rows.drop_first()[r] == rows[r + 1]);
        }
        lemma_width_maximum(rows.drop_first(), column);
        assert forall|r: int| 0 <= r < rows.len() implies width(escape(rows[r][column])) <= widest(
            rows,
            column,
        ) by {
            if r > 0 {
                assert(rows.drop_first()[r - 1] == rows[r]);
            }
        }
        if widest(rows, column) != 3 {
            if width(escape(rows[0][column])) >= widest(rows.drop_first(), column) {
                assert(widest(rows, column) == width(escape(rows[0][column])));
            } else {
                let witness = choose|r: int|
                    0 <= r < rows.drop_first().len() && widest(rows.drop_first(), column) == width(
                        escape(rows.drop_first()[r][column]),
                    );
                assert(rows.drop_first()[witness] == rows[witness + 1]);
                assert(widest(rows, column) == width(escape(rows[witness + 1][column])));
            }
        }
    }
}

/// Applies the column maximum lemma to a well-formed canonical table.
///
/// Requires wf(t) and a column within the table alignment sequence. It proves
/// the computed width bounds every escaped payload and equals either three or
/// an attained emitted-cell width.
pub proof fn lemma_width(t: TableView, column: int)
    requires
        wf(t),
        0 <= column < t.align.len(),
    ensures
        widths(t)[column] >= 3,
        forall|r: int|
            0 <= r < t.rows.len() ==> width(escape(t.rows[r][column])) <= widths(t)[column],
        widths(t)[column] == 3 || exists|r: int|
            0 <= r < t.rows.len() && widths(t)[column] == width(escape(t.rows[r][column])),
{
    lemma_width_maximum(t.rows, column);
}

} // verus!
