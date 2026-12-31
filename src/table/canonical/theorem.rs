//! Composes the canonical table lemmas into the render/parse round-trip proof.
//!
//! The theorem combines cell escaping and row inversion, emitted-width and
//! padding facts, and delimiter alignment recovery from the neighbouring lemma
//! modules. Under `model::wf`, it establishes the local canonical
//! model property and makes no claim about production reflow or pass ordering.
use vstd::prelude::*;

use super::{
    Align,
    delimiter_lemmas::lemma_delimiter_row,
    escape_lemmas::lemma_escape_unescape,
    model::*,
    render_lines_lemmas::lemma_render_lines,
    row_lemmas::lemma_split_cells_of_join,
    text_spec::*,
    width_lemmas::lemma_width,
};
verus! {

broadcast use vstd::seq::group_seq_axioms;

/// Proves parsing a canonical rendering recovers the complete table.
///
/// Requires wf(t): at least one rectangular content row and one alignment
/// per column, with normalized payloads. The proof composes cell escaping,
/// padding removal, emitted-width selection, and delimiter alignment.
pub proof fn lemma_round_trip(t: TableView)
    requires
        wf(t),
    ensures
        parse(render(t)) == Some(t),
{
    lemma_render_lines(t);
    assert forall|c: int| 0 <= c < t.align.len() implies widths(t)[c] >= 3 by {
        lemma_width(t, c);
    }
    assert forall|r: int| 0 <= r < t.rows.len() implies parse_row(render_row(t.rows[r], widths(t)))
        == t.rows[r] by {
        assert forall|c: int| 0 <= c < t.rows[r].len() implies
            unescape(escape(t.rows[r][c])) == t.rows[r][c] by {
            lemma_escape_unescape(t.rows[r][c]);
        }
        lemma_split_cells_of_join(t.rows[r], widths(t));
    }
    lemma_delimiter_row(t.align, widths(t));
    assert(parsed_rows(render(t)) =~= t.rows);
    assert(parse_alignments(parse_row(render(t)[1])) == Some(t.align));
}

/// Shows the round-trip theorem holds for a concrete two-row witness.
///
/// The first row contains the literal escaped-pipe payload and a CJK payload.
/// This proof witnesses the theorem domain with arbitrary content and explicit
/// left and right alignment; it has no input preconditions.
pub proof fn lemma_literal_witness()
    ensures
        parse(
            render(
                TableView {
                    rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
                    align: seq![Align::Left, Align::Right],
                },
            ),
        ) == Some(
            TableView {
                rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
                align: seq![Align::Left, Align::Right],
            },
        ),
{
    let t = TableView {
        rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
        align: seq![Align::Left, Align::Right],
    };
    assert(wf(t));
    lemma_round_trip(t);
    assert(parse(
        render(
            TableView {
                rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
                align: seq![Align::Left, Align::Right],
            },
        ),
    ) == Some(
        TableView {
            rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
            align: seq![Align::Left, Align::Right],
        },
    ));
}

} // verus!
verus! {

/// Checks the verified executable pair on concrete Rust string and vector values.
///
/// The body constructs a two-row table with an escaped-pipe payload and a CJK
/// cell, then calls the same executable renderer and parser used by Cargo. It
/// has no preconditions and connects the sequence theorem to those bodies.
pub fn verify_literal_execution() {
    let t = super::Table {
        rows: vec![vec!["\\|".to_owned(),"漢漢".to_owned()],vec!["a".to_owned(),"b".to_owned()]],
        align: vec![Align::Left,Align::Right],
    };
    proof {
        reveal_strlit("\\|");
        reveal_strlit("漢漢");
        reveal_strlit("a");
        reveal_strlit("b");
        assert(t.rows@[0]@[0]@ == seq!['\\', '|']);
        assert(t.rows@[0]@[1]@ == seq!['漢', '漢']);
        assert(t.rows@[1]@[0]@ == seq!['a']);
        assert(t.rows@[1]@[1]@ == seq!['b']);
        assert(row_view(t.rows@[0]@) =~= seq![seq!['\\', '|'], seq!['漢', '漢']]);
        assert(row_view(t.rows@[1]@) =~= seq![seq!['a'], seq!['b']]);
        assert(t@.rows =~= seq![
            seq![seq!['\\', '|'], seq!['漢', '漢']],
            seq![seq!['a'], seq!['b']],
        ]);
        assert(t@ == TableView {
            rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
            align: seq![Align::Left, Align::Right],
        });
        assert(wf(t@));
        lemma_round_trip(t@);
    }
    let rendered = super::render::canonical_render(&t);
    let parsed = super::parse::canonical_parse(&rendered);
    proof {
        assert(parsed.is_some());
        assert(parsed.unwrap()@ == TableView {
            rows: seq![seq![seq!['\\', '|'], seq!['漢', '漢']], seq![seq!['a'], seq!['b']]],
            align: seq![Align::Left, Align::Right],
        });
    }
}

} // verus!

verus! {
/// Re-rendering a parsed canonical table keeps the delimiter and all data rows.
pub proof fn lemma_canonical_layout_is_stable(t: TableView)
    requires wf(t),
    ensures
        render(t).len() == t.rows.len() + 1,
        parse(render(t)) == Some(t),
        render(parse(render(t)).unwrap()) == render(t),
{
    lemma_round_trip(t);
}

/// The nonempty neighbour of the two rejected pipe-only examples.
pub proof fn lemma_three_line_layout()
{
    let t = TableView {
        rows: seq![seq![seq!['a'], seq!['b', 'b']], seq![seq!['c', 'c', 'c'], seq!['d']]],
        align: seq![Align::None, Align::None],
    };
    assert(wf(t));
    lemma_canonical_layout_is_stable(t);
    assert(render(t).len() == 3);
}
}
