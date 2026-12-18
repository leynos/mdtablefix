//! Proves how the outer pipe borders of rendered rows are recovered.
//!
//! These lemmas strip the first and last boundary from `model::render_row`
//! output without inspecting cell payloads. `row_lemmas` uses them to connect
//! the structural row shape to the cell-splitting and padding proofs.
use vstd::prelude::*;

use super::{
    escape_lemmas::lemma_seq_concat_assoc,
    model::{padded, render_row, row_tail, strip_borders},
};

verus! {

/// The rendered row tail always has its structural final pipe.
pub proof fn lemma_row_tail_last_pipe(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() > 0 && row.len() == ws.len(),
    ensures
        row_tail(row, ws).len() >= 2 && row_tail(row, ws).last() == '|',
    decreases row.len(),
{
    broadcast use vstd::seq::group_seq_axioms;

    reveal(row_tail);
    if row.len() == 1 {
        assert(row_tail(row, ws) == padded(row[0], ws[0]) + seq![' ', '|']);
        assert(row_tail(row, ws).len() == padded(row[0], ws[0]).len() + 2);
        assert(row_tail(row, ws).last() == '|');
    } else {
        lemma_row_tail_last_pipe(row.drop_first(), ws.drop_first());
        assert(row_tail(row, ws) == padded(row[0], ws[0]) + (seq![' ', '|', ' '] + row_tail(
            row.drop_first(),
            ws.drop_first(),
        )));
        lemma_seq_concat_assoc(
            padded(row[0], ws[0]),
            seq![' ', '|', ' '],
            row_tail(row.drop_first(), ws.drop_first()),
        );
        assert(row_tail(row, ws).last() == row_tail(row.drop_first(), ws.drop_first()).last());
        assert(row_tail(row, ws).len() >= 2);
    }
}

/// The character before the structural final pipe is the renderer's space.
pub proof fn lemma_row_tail_before_last_pipe(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() > 0 && row.len() == ws.len(),
    ensures
        row_tail(row, ws).len() >= 2 && row_tail(row, ws)[row_tail(row, ws).len() - 2] == ' ',
    decreases row.len(),
{
    broadcast use vstd::seq::group_seq_axioms;

    reveal(row_tail);
    if row.len() == 1 {
        assert(row_tail(row, ws) == padded(row[0], ws[0]) + seq![' ', '|']);
        assert(row_tail(row, ws).len() == padded(row[0], ws[0]).len() + 2);
        assert(row_tail(row, ws)[row_tail(row, ws).len() - 2] == ' ');
    } else {
        lemma_row_tail_before_last_pipe(row.drop_first(), ws.drop_first());
        assert(row_tail(row, ws) == padded(row[0], ws[0]) + (seq![' ', '|', ' '] + row_tail(
            row.drop_first(),
            ws.drop_first(),
        )));
        lemma_seq_concat_assoc(
            padded(row[0], ws[0]),
            seq![' ', '|', ' '],
            row_tail(row.drop_first(), ws.drop_first()),
        );
        assert(row_tail(row, ws)[row_tail(row, ws).len() - 2] == row_tail(
            row.drop_first(),
            ws.drop_first(),
        )[row_tail(row.drop_first(), ws.drop_first()).len() - 2]);
    }
}

/// Removing the outer pipes leaves one leading space and all row cells.
pub proof fn lemma_strip_rendered_row(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() > 0 && row.len() == ws.len(),
    ensures
        strip_borders(render_row(row, ws)) =~= seq![' '] + row_tail(row, ws).drop_last(),
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_row_tail_last_pipe(row, ws);
    lemma_row_tail_before_last_pipe(row, ws);
    reveal(render_row);
    reveal(strip_borders);
    let tail = row_tail(row, ws);
    let line = seq!['|', ' '] + tail;
    assert(line.len() == 2 + tail.len());
    assert(line[0] == '|');
    assert(line.last() == '|');
    assert(line[line.len() - 2] == ' ');
    assert(strip_borders(line) == line.subrange(1, line.len() as int - 1));
    assert(line.subrange(1, line.len() as int - 1).len() == (seq![' '] + tail.drop_last()).len());
    assert forall|i: int|
        0 <= i < line.subrange(1, line.len() as int - 1).len() implies line.subrange(
        1,
        line.len() as int - 1,
    )[i] == (seq![' '] + tail.drop_last())[i] by {
        if i == 0 {
            assert(line.subrange(1, line.len() as int - 1)[i] == line[1]);
            assert(line[1] == ' ');
            assert((seq![' '] + tail.drop_last())[i] == ' ');
        } else {
            assert(line.subrange(1, line.len() as int - 1)[i] == line[i + 1]);
            assert(line[i + 1] == tail[i - 1]);
            assert((seq![' '] + tail.drop_last())[i] == tail.drop_last()[i - 1]);
            assert(tail.drop_last()[i - 1] == tail[i - 1]);
        }
    }
}

} // verus!
