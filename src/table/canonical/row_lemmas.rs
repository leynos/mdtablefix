//! Proves that parsing a rendered row recovers its normalized cells.
//!
//! The lemmas invert `model`'s padded row construction, using
//! `escape_lemmas` for escaped pipes, `row_borders` for boundary removal, and
//! `text_spec` for splitting and trimming. They provide the row-level step
//! used by the round-trip theorem.
use vstd::prelude::*;

use super::{
    escape_lemmas::{lemma_seq_concat_assoc, lemma_split_escape_prefix},
    model::{padded, parse_row, payload_wf, render_row, row_tail},
    row_borders::{lemma_row_tail_last_pipe, lemma_strip_rendered_row},
    text_spec::{escape, spaces, split, trim, trim_end, trim_start},
    trim_lemmas::{lemma_padding, normalized},
};

verus! {

/// Equates appending a character with concatenating a singleton sequence.
pub proof fn lemma_push_concat<A>(s: Seq<A>, c: A)
    ensures
        s.push(c) =~= s + seq![c],
{
    broadcast use vstd::seq::group_seq_axioms;

    assert(s.push(c).len() == (s + seq![c]).len());
    assert forall|i: int| 0 <= i < s.push(c).len() implies s.push(c)[i] == (s + seq![c])[i] by {
        if i < s.len() {
            assert(s.push(c)[i] == s[i]);
            assert((s + seq![c])[i] == s[i]);
        } else {
            assert(i == s.len());
            assert(s.push(c)[i] == c);
            assert((s + seq![c])[i] == c);
        }
    }
}

/// Gives each constant-space sequence its length and character values.
pub proof fn lemma_spaces_properties(n: nat)
    ensures
        spaces(n).len() == n,
        forall|i: int| 0 <= i < n ==> spaces(n)[i] == ' ',
{
    broadcast use vstd::seq::group_seq_axioms;

    assert(spaces(n).len() == n);
    assert forall|i: int| 0 <= i < n implies spaces(n)[i] == ' ' by {
        assert(spaces(n)[i] == ' ');
    }
}

/// Splits off the first space from a non-empty constant-space sequence.
pub proof fn lemma_spaces_step(n: nat)
    requires
        n > 0,
    ensures
        spaces(n) =~= seq![' '] + spaces((n - 1) as nat),
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_spaces_properties(n);
    lemma_spaces_properties((n - 1) as nat);
    assert(spaces(n).len() == (seq![' '] + spaces((n - 1) as nat)).len());
    assert forall|i: int| 0 <= i < n implies spaces(n)[i] == (seq![' '] + spaces(
        (n - 1) as nat,
    ))[i] by {
        if i == 0 {
            assert(spaces(n)[i] == ' ');
            assert((seq![' '] + spaces((n - 1) as nat))[i] == ' ');
        } else {
            assert((seq![' '] + spaces((n - 1) as nat))[i] == spaces((n - 1) as nat)[i - 1]);
            assert(spaces((n - 1) as nat)[i - 1] == ' ');
            assert(spaces(n)[i] == ' ');
        }
    }
}

/// Appending one space extends the constant-space sequence by one character.
pub proof fn lemma_spaces_append(n: nat)
    ensures
        spaces(n) + seq![' '] =~= spaces(n + 1),
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_spaces_properties(n);
    lemma_spaces_properties(n + 1);
    assert(spaces(n).len() == n);
    assert((spaces(n) + seq![' ']).len() == n + 1);
    assert forall|i: int| 0 <= i < n + 1 implies (spaces(n) + seq![' '])[i] == spaces(n + 1)[i] by {
        if i < n {
            assert((spaces(n) + seq![' '])[i] == ' ');
            assert(spaces(n + 1)[i] == ' ');
        } else {
            assert(i == n);
            assert((spaces(n) + seq![' '])[i] == ' ');
            assert(spaces(n + 1)[i] == ' ');
        }
    }
}

/// Splitting a space prefix is equivalent to appending it to the cell prefix.
pub proof fn lemma_split_spaces_prefix(n: nat, suffix: Seq<char>, current: Seq<char>)
    ensures
        split(spaces(n) + suffix, current) == split(suffix, current + spaces(n)),
    decreases n,
{
    broadcast use vstd::seq::group_seq_axioms;

    if n > 0 {
        lemma_spaces_step(n);
        if n > 1 {
            lemma_spaces_step((n - 1) as nat);
        }
        lemma_split_spaces_prefix((n - 1) as nat, suffix, current.push(' '));
        lemma_push_concat(current, ' ');
        lemma_seq_concat_assoc(current, seq![' '], spaces((n - 1) as nat));
        lemma_seq_concat_assoc(seq![' '], spaces((n - 1) as nat), suffix);
        reveal(split);
        assert((seq![' '] + (spaces((n - 1) as nat) + suffix))[0] == ' ');
        assert((seq![' '] + (spaces((n - 1) as nat) + suffix)).drop_first() =~= spaces(
            (n - 1) as nat,
        ) + suffix);
        assert(split(seq![' '] + (spaces((n - 1) as nat) + suffix), current) == split(
            spaces((n - 1) as nat) + suffix,
            current.push(' '),
        ));
        assert(current.push(' ') + spaces((n - 1) as nat) =~= current + spaces(n));
        assert((seq![' '] + spaces((n - 1) as nat)) + suffix =~= seq![' '] + (spaces((n - 1) as nat)
            + suffix));
    }
}

/// Splitting spaces followed by a delimiter emits one trimmed cell.
pub proof fn lemma_split_spaces_delimiter(n: nat, suffix: Seq<char>, current: Seq<char>)
    requires
        suffix.len() > 0 && suffix[0] == '|',
    ensures
        split(spaces(n) + suffix, current) == seq![trim(current + spaces(n))] + split(
            suffix.drop_first(),
            Seq::<char>::empty(),
        ),
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_split_spaces_prefix(n, suffix, current);
    reveal(split);
}

/// The renderer's cell padding is the payload followed by a fixed run of spaces.
pub open spec fn padding_count(s: Seq<char>, w: nat) -> nat {
    if w >= super::model::width(escape(s)) {
        (w - super::model::width(escape(s))) as nat
    } else {
        0
    }
}

/// Exposes the padding count selected by the renderer's width rule.
pub proof fn lemma_padded_shape(s: Seq<char>, w: nat)
    ensures
        padded(s, w) == escape(s) + spaces(padding_count(s, w)),
{
    reveal(padded);
}

/// A final padded cell followed by its removed border pipe parses as one payload.
pub proof fn lemma_split_final_cell(s: Seq<char>, w: nat)
    requires
        payload_wf(s),
    ensures
        split(seq![' '] + padded(s, w) + seq![' '], Seq::<char>::empty()) == seq![s],
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_padded_shape(s, w);
    let n = padding_count(s, w);
    lemma_spaces_append(n);
    lemma_seq_concat_assoc(seq![' '], escape(s), spaces(n) + seq![' ']);
    lemma_seq_concat_assoc(escape(s), spaces(n), seq![' ']);
    assert(seq![' '] + padded(s, w) + seq![' '] =~= seq![' '] + (escape(s) + (spaces(n) + seq![
        ' ',
    ])));
    lemma_split_spaces_prefix(1, escape(s) + (spaces(n) + seq![' ']), Seq::<char>::empty());
    lemma_split_escape_prefix(s, spaces(n) + seq![' '], seq![' ']);
    assert(spaces(n) + seq![' '] =~= spaces(n + 1));
    lemma_split_spaces_prefix(n + 1, Seq::<char>::empty(), seq![' '] + s);
    assert(normalized(s));
    lemma_spaces_step(1);
    assert(spaces(1) =~= seq![' ']);
    lemma_padding(s, 1, n + 1);
    assert(trim(seq![' '] + s + spaces(n + 1)) == s);
    reveal(split);
    assert(split(Seq::<char>::empty(), seq![' '] + s + spaces(n + 1)) == seq![s]);
}

/// One non-final padded cell splits from its following cells at the delimiter.
pub proof fn lemma_split_nonfinal_cell(s: Seq<char>, w: nat, suffix: Seq<char>)
    requires
        payload_wf(s),
    ensures
        split(seq![' '] + padded(s, w) + seq![' ', '|', ' '] + suffix, Seq::<char>::empty())
            == seq![s] + split(seq![' '] + suffix, Seq::<char>::empty()),
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_padded_shape(s, w);
    let n = padding_count(s, w);
    lemma_spaces_append(n);
    lemma_seq_concat_assoc(seq![' '], escape(s), spaces(n) + (seq![' ', '|', ' '] + suffix));
    lemma_seq_concat_assoc(escape(s), spaces(n), seq![' ', '|', ' '] + suffix);
    lemma_seq_concat_assoc(spaces(n), seq![' '], seq!['|', ' '] + suffix);
    lemma_seq_concat_assoc(seq!['|', ' '], suffix, Seq::<char>::empty());
    assert(spaces(n) + (seq![' ', '|', ' '] + suffix) =~= spaces(n + 1) + (seq!['|', ' ']
        + suffix));
    assert(seq![' '] + padded(s, w) + seq![' ', '|', ' '] + suffix =~= seq![' '] + (escape(s) + (
    spaces(n + 1) + (seq!['|', ' '] + suffix))));
    lemma_split_spaces_prefix(
        1,
        escape(s) + (spaces(n + 1) + (seq!['|', ' '] + suffix)),
        Seq::<char>::empty(),
    );
    lemma_split_escape_prefix(s, spaces(n + 1) + (seq!['|', ' '] + suffix), seq![' ']);
    lemma_split_spaces_delimiter(n + 1, seq!['|', ' '] + suffix, seq![' '] + s);
    assert(normalized(s));
    lemma_spaces_step(1);
    assert(spaces(1) =~= seq![' ']);
    lemma_padding(s, 1, n + 1);
    assert(trim(seq![' '] + s + spaces(n + 1)) == s);
    reveal(split);
    assert((seq!['|', ' '] + suffix).drop_first() =~= seq![' '] + suffix);
    assert(split(seq![' '] + suffix, Seq::<char>::empty()) == split(
        (seq!['|', ' '] + suffix).drop_first(),
        Seq::<char>::empty(),
    ));
}

/// Splitting joined, padded payloads recovers their original cell sequence.
pub proof fn lemma_split_row_tail(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() > 0,
        row.len() == ws.len(),
        forall|i: int| 0 <= i < row.len() ==> payload_wf(row[i]),
    ensures
        split(seq![' '] + row_tail(row, ws).drop_last(), Seq::<char>::empty()) == row,
    decreases row.len(),
{
    broadcast use vstd::seq::group_seq_axioms;

    reveal(row_tail);
    if row.len() == 1 {
        lemma_split_final_cell(row[0], ws[0]);
        Seq::drop_last_distributes_over_add(padded(row[0], ws[0]), seq![' ', '|']);
        assert(row_tail(row, ws) == padded(row[0], ws[0]) + seq![' ', '|']);
        assert(row_tail(row, ws).drop_last() =~= padded(row[0], ws[0]) + seq![' ']);
        assert(seq![' '] + row_tail(row, ws).drop_last() =~= seq![' '] + padded(row[0], ws[0])
            + seq![' ']);
        assert(row == seq![row[0]]);
    } else {
        let tail = row.drop_first();
        let tail_widths = ws.drop_first();
        lemma_split_row_tail(tail, tail_widths);
        lemma_row_tail_last_pipe(tail, tail_widths);
        let suffix = row_tail(tail, tail_widths).drop_last();
        Seq::drop_last_distributes_over_add(
            padded(row[0], ws[0]),
            seq![' ', '|', ' '] + row_tail(tail, tail_widths),
        );
        Seq::drop_last_distributes_over_add(seq![' ', '|', ' '], row_tail(tail, tail_widths));
        assert(row_tail(row, ws).drop_last() =~= padded(row[0], ws[0]) + (seq![' ', '|', ' ']
            + suffix));
        lemma_seq_concat_assoc(padded(row[0], ws[0]), seq![' ', '|', ' '], suffix);
        lemma_seq_concat_assoc(seq![' '], padded(row[0], ws[0]) + seq![' ', '|', ' '], suffix);
        assert(seq![' '] + row_tail(row, ws).drop_last() =~= seq![' '] + padded(row[0], ws[0])
            + seq![' ', '|', ' '] + suffix);
        lemma_split_nonfinal_cell(row[0], ws[0], suffix);
        assert(split(seq![' '] + row_tail(row, ws).drop_last(), Seq::<char>::empty()) == seq![
            row[0],
        ] + split(seq![' '] + suffix, Seq::<char>::empty()));
        assert(row == seq![row[0]] + tail);
    }
    assert(split(seq![' '] + row_tail(row, ws).drop_last(), Seq::<char>::empty()) == row);
}

/// Every well-formed emitted row parses back to its cell sequence.
pub proof fn lemma_split_cells_of_join(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() > 0,
        row.len() == ws.len(),
        forall|i: int| 0 <= i < row.len() ==> payload_wf(row[i]),
    ensures
        parse_row(render_row(row, ws)) == row,
{
    broadcast use vstd::seq::group_seq_axioms;

    lemma_row_tail_last_pipe(row, ws);
    lemma_strip_rendered_row(row, ws);
    lemma_split_row_tail(row, ws);
    reveal(parse_row);
    reveal(trim);
    reveal(trim_start);
    reveal(trim_end);
    assert(trim(render_row(row, ws)) == render_row(row, ws));
}

} // verus!
