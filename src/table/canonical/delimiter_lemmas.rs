//! Specifies and proves recovery of the canonical table's alignment row.
//!
//! `delimiter_cells` builds the separator cells and `delimiter_widths` records
//! their emitted widths. The lemmas connect `model::separator` and
//! `separator_lemmas` to `row_lemmas`, showing that the parser recovers one
//! alignment per column from the distinguished delimiter row.
use vstd::prelude::*;

use super::{
    Align,
    model::*,
    row_lemmas::lemma_split_cells_of_join,
    separator_lemmas::*,
    text_spec::*,
};
verus! {

broadcast use vstd::seq::group_seq_axioms;

/// Builds one alignment spelling per column from the supplied widths.
///
/// Callers must provide equal-length alignment and width sequences so every
/// indexed width exists. The output retains the column order.
pub open spec fn delimiter_cells(a: Seq<Align>, ws: Seq<nat>) -> Seq<Seq<char>> {
    Seq::new(a.len(), |i: int| separator(a[i], ws[i]))
}

/// Measures each generated separator after applying the renderer escape rule.
///
/// Callers must provide equal-length alignment and width sequences. Since
/// separator cells contain no pipes, escaping leaves their spelling unchanged.
pub open spec fn delimiter_widths(a: Seq<Align>, ws: Seq<nat>) -> Seq<nat> {
    Seq::new(a.len(), |i: int| width(escape(separator(a[i], ws[i]))))
}

/// Shows escaping leaves a sequence without pipes unchanged.
///
/// The precondition excludes a pipe from every payload position.
pub proof fn lemma_escape_identity(s: Seq<char>)
    requires
        forall|i: int| 0 <= i < s.len() ==> s[i] != '|',
    ensures
        escape(s) == s,
    decreases s.len(),
{
    if s.len() > 0 {
        lemma_escape_identity(s.drop_first());
        assert(seq![s[0]] + s.drop_first() =~= s);
    }
}

/// Equates the aligned delimiter tail with an ordinary padded row tail.
///
/// Requires one width per alignment. This lets the cell-splitting proof
/// recover the generated separator cells using the same row lemma.
pub proof fn lemma_delimiter_tail(a: Seq<Align>, ws: Seq<nat>)
    requires
        a.len() == ws.len(),
    ensures
        separator_tail(a, ws) == row_tail(delimiter_cells(a, ws), delimiter_widths(a, ws)),
    decreases a.len(),
{
    if a.len() > 0 {
        lemma_separator_shape(a[0], ws[0]);
        lemma_escape_identity(separator(a[0], ws[0]));
        assert(spaces(0) == Seq::<char>::empty());
        assert(padded(separator(a[0], ws[0]), width(escape(separator(a[0], ws[0])))) == separator(
            a[0],
            ws[0],
        ));
        lemma_delimiter_tail(a.drop_first(), ws.drop_first());
        assert(delimiter_cells(a, ws).drop_first() =~= delimiter_cells(
            a.drop_first(),
            ws.drop_first(),
        ));
        assert(delimiter_widths(a, ws).drop_first() =~= delimiter_widths(
            a.drop_first(),
            ws.drop_first(),
        ));
    }
}

/// Proves parsing the rendered delimiter recovers every alignment in order.
///
/// Requires at least one column and equal-length alignment and width
/// sequences. Each separator is also shown to be a normalized payload, so the
/// shared row-splitting lemma applies.
pub proof fn lemma_delimiter_row(a: Seq<Align>, ws: Seq<nat>)
    requires
        a.len() > 0,
        a.len() == ws.len(),
    ensures
        parse_row(render_separator(a, ws)) == delimiter_cells(a, ws),
        parse_alignments(parse_row(render_separator(a, ws))) == Some(a),
{
    let cells = delimiter_cells(a, ws);
    assert forall|i: int| 0 <= i < cells.len() implies payload_wf(cells[i]) by {
        lemma_separator_shape(a[i], ws[i]);
        assert forall|j: int| 0 <= j < cells[i].len() implies cells[i][j] != '\n' && cells[i][j]
            != '\r' by {
            assert(cells[i][j] == '-' || cells[i][j] == ':');
        }
    }
    lemma_delimiter_tail(a, ws);
    assert(render_separator(a, ws) == render_row(cells, delimiter_widths(a, ws)));
    lemma_split_cells_of_join(cells, delimiter_widths(a, ws));
    assert forall|i: int| 0 <= i < cells.len() implies alignment(cells[i]) == Some(a[i]) by {
        lemma_separator_alignment(a[i], ws[i]);
    }
    assert(cells.map(|i: int, s: Seq<char>| alignment(s).unwrap()) =~= a);
}

} // verus!
