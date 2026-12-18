//! Proves canonical rendering produces lines without embedded line breaks.
//!
//! The lemmas apply `model`'s row and separator constructors to safe payloads
//! and establish that escaping and padding preserve line-break freedom. The
//! resulting guarantee supplies the line structure expected by `model::parse`.
use vstd::prelude::*;

use super::{
    model::{
        TableView,
        dashes,
        lines_ok,
        padded,
        render,
        render_row,
        render_separator,
        rendered_body,
        row_tail,
        separator,
        separator_tail,
        wf,
        widths,
    },
    normalize_lemmas::no_breaks,
    separator_lemmas::lemma_separator_shape,
    text_spec::{escape, spaces},
};
verus! {

broadcast use vstd::seq_lib::group_seq_properties;

/// Reports whether every payload cell in a row excludes CR and LF.
pub open spec fn safe_row(row: Seq<Seq<char>>) -> bool {
    forall|c: int| 0 <= c < row.len() ==> no_breaks(row[c])
}

/// Proves concatenation preserves no_breaks when both parts satisfy it.
pub proof fn lemma_no_breaks_concat(left: Seq<char>, right: Seq<char>)
    requires
        no_breaks(left),
        no_breaks(right),
    ensures
        no_breaks(left + right),
{
    assert forall|i: int| 0 <= i < (left + right).len() implies (left + right)[i] != '\n' && (left
        + right)[i] != '\r' by {
        if i < left.len() {
            assert((left + right)[i] == left[i]);
        } else {
            assert((left + right)[i] == right[i - left.len()]);
        }
    }
}

/// Proves escaping a line-break-free payload introduces no line break.
///
/// Requires no_breaks(s).
pub proof fn lemma_escape_no_breaks(s: Seq<char>)
    requires
        no_breaks(s),
    ensures
        no_breaks(escape(s)),
    decreases s.len(),
{
    if s.len() > 0 {
        assert(no_breaks(s.drop_first()));
        lemma_escape_no_breaks(s.drop_first());
        if s[0] == '|' {
            assert(escape(s) == seq!['\\', '|'] + escape(s.drop_first()));
            assert(no_breaks(seq!['\\', '|']));
            lemma_no_breaks_concat(seq!['\\', '|'], escape(s.drop_first()));
        } else {
            assert(escape(s) == seq![s[0]] + escape(s.drop_first()));
            assert(no_breaks(seq![s[0]]));
            lemma_no_breaks_concat(seq![s[0]], escape(s.drop_first()));
        }
    }
}

/// Proves any natural-length ASCII space sequence contains no line breaks.
pub proof fn lemma_spaces_no_breaks(n: nat)
    ensures
        no_breaks(spaces(n)),
{
    assert forall|i: int| 0 <= i < spaces(n).len() implies spaces(n)[i] != '\n' && spaces(n)[i]
        != '\r' by {
        assert(spaces(n)[i] == ' ');
    }
}

/// Proves any natural-length dash sequence contains no line breaks.
pub proof fn lemma_dashes_no_breaks(n: nat)
    ensures
        no_breaks(dashes(n)),
{
    assert forall|i: int| 0 <= i < dashes(n).len() implies dashes(n)[i] != '\n' && dashes(n)[i]
        != '\r' by {
        assert(dashes(n)[i] == '-');
    }
}

/// Proves escaped payload and layout padding contain no CR or LF.
///
/// Requires no_breaks(s); the width is otherwise unrestricted.
pub proof fn lemma_padded_no_breaks(s: Seq<char>, w: nat)
    requires
        no_breaks(s),
    ensures
        no_breaks(padded(s, w)),
{
    lemma_escape_no_breaks(s);
    lemma_spaces_no_breaks(
        if w >= super::model::width(escape(s)) {
            (w - super::model::width(escape(s))) as nat
        } else {
            0
        },
    );
    assert(padded(s, w) == escape(s) + spaces(
        if w >= super::model::width(escape(s)) {
            (w - super::model::width(escape(s))) as nat
        } else {
            0
        },
    ));
    lemma_no_breaks_concat(
        escape(s),
        spaces(
            if w >= super::model::width(escape(s)) {
                (w - super::model::width(escape(s))) as nat
            } else {
                0
            },
        ),
    );
}

/// Proves a generated alignment separator contains no CR or LF.
///
/// No precondition is needed for an alignment and natural width.
pub proof fn lemma_separator_no_breaks(a: super::Align, w: nat)
    ensures
        no_breaks(separator(a, w)),
{
    lemma_separator_shape(a, w);
    assert forall|i: int| 0 <= i < separator(a, w).len() implies separator(a, w)[i] != '\n'
        && separator(a, w)[i] != '\r' by {
        assert(separator(a, w)[i] == '-' || separator(a, w)[i] == ':');
    }
}

/// Proves joining a row and its padding produces no physical line breaks.
///
/// Requires matching cell and width counts and safe_row(row).
pub proof fn lemma_row_tail_no_breaks(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() == ws.len(),
        safe_row(row),
    ensures
        no_breaks(row_tail(row, ws)),
    decreases row.len(),
{
    if row.len() > 0 {
        lemma_padded_no_breaks(row[0], ws[0]);
        let gap = if row.len() == 1 {
            seq![' ', '|']
        } else {
            seq![' ', '|', ' ']
        };
        assert(no_breaks(gap));
        if row.len() == 1 {
            assert(row_tail(row, ws) == padded(row[0], ws[0]) + gap);
            lemma_no_breaks_concat(padded(row[0], ws[0]), gap);
        } else {
            assert(row.drop_first().len() == ws.drop_first().len());
            assert(safe_row(row.drop_first())) by {
                assert forall|c: int| 0 <= c < row.drop_first().len() implies no_breaks(
                    row.drop_first()[c],
                ) by {
                    assert(row.drop_first()[c] == row[c + 1]);
                }
            }
            lemma_row_tail_no_breaks(row.drop_first(), ws.drop_first());
            assert(row_tail(row, ws) == padded(row[0], ws[0]) + (gap + row_tail(
                row.drop_first(),
                ws.drop_first(),
            )));
            lemma_no_breaks_concat(gap, row_tail(row.drop_first(), ws.drop_first()));
            lemma_no_breaks_concat(
                padded(row[0], ws[0]),
                gap + row_tail(row.drop_first(), ws.drop_first()),
            );
        }
    }
}

/// Proves the complete rendered row contains no CR or LF.
///
/// Requires matching cell and width counts and safe_row(row).
pub proof fn lemma_render_row_no_breaks(row: Seq<Seq<char>>, ws: Seq<nat>)
    requires
        row.len() == ws.len(),
        safe_row(row),
    ensures
        no_breaks(render_row(row, ws)),
{
    lemma_row_tail_no_breaks(row, ws);
    assert(no_breaks(seq!['|', ' ']));
    lemma_no_breaks_concat(seq!['|', ' '], row_tail(row, ws));
}

/// Proves the joined alignment cells and boundaries contain no line breaks.
///
/// Requires one width per alignment.
pub proof fn lemma_separator_tail_no_breaks(align: Seq<super::Align>, ws: Seq<nat>)
    requires
        align.len() == ws.len(),
    ensures
        no_breaks(separator_tail(align, ws)),
    decreases align.len(),
{
    if align.len() > 0 {
        lemma_separator_no_breaks(align[0], ws[0]);
        let gap = if align.len() == 1 {
            seq![' ', '|']
        } else {
            seq![' ', '|', ' ']
        };
        assert(no_breaks(gap));
        if align.len() == 1 {
            assert(separator_tail(align, ws) == separator(align[0], ws[0]) + gap);
            lemma_no_breaks_concat(separator(align[0], ws[0]), gap);
        } else {
            assert(align.drop_first().len() == ws.drop_first().len());
            lemma_separator_tail_no_breaks(align.drop_first(), ws.drop_first());
            assert(separator_tail(align, ws) == separator(align[0], ws[0]) + (gap + separator_tail(
                align.drop_first(),
                ws.drop_first(),
            )));
            lemma_no_breaks_concat(gap, separator_tail(align.drop_first(), ws.drop_first()));
            lemma_no_breaks_concat(
                separator(align[0], ws[0]),
                gap + separator_tail(align.drop_first(), ws.drop_first()),
            );
        }
    }
}

/// Proves the complete rendered delimiter row contains no CR or LF.
///
/// Requires one width per alignment.
pub proof fn lemma_render_separator_no_breaks(align: Seq<super::Align>, ws: Seq<nat>)
    requires
        align.len() == ws.len(),
    ensures
        no_breaks(render_separator(align, ws)),
{
    lemma_separator_tail_no_breaks(align, ws);
    assert(no_breaks(seq!['|', ' ']));
    lemma_no_breaks_concat(seq!['|', ' '], separator_tail(align, ws));
}

/// Proves rendering a well-formed table produces physical lines without CR/LF.
///
/// Requires wf(t), which excludes line breaks from every payload.
pub proof fn lemma_render_lines(t: TableView)
    requires
        wf(t),
    ensures
        lines_ok(render(t)),
{
    let ws = widths(t);
    assert(ws.len() == t.align.len());
    assert forall|r: int| 0 <= r < t.rows.len() implies t.rows[r].len() == ws.len() by {
        assert(t.rows[r].len() == t.align.len());
    }
    assert forall|r: int| 0 <= r < t.rows.len() implies safe_row(t.rows[r]) by {
        assert forall|c: int| 0 <= c < t.rows[r].len() implies no_breaks(t.rows[r][c]) by {
            assert forall|i: int| 0 <= i < t.rows[r][c].len() implies t.rows[r][c][i] != '\n'
                && t.rows[r][c][i] != '\r' by {
                assert(super::model::payload_wf(t.rows[r][c]));
            }
        }
    }
    assert forall|r: int| 0 <= r < t.rows.len() implies no_breaks(render_row(t.rows[r], ws)) by {
        lemma_render_row_no_breaks(t.rows[r], ws);
    }
    lemma_render_separator_no_breaks(t.align, ws);
    if t.rows.len() == 0 {
        assert(render(t) == Seq::<Seq<char>>::empty());
    } else {
        let body = t.rows.drop_first();
        assert forall|r: int| 0 <= r < body.len() implies body[r].len() == ws.len() by {
            assert(body[r] == t.rows[r + 1]);
        }
        assert forall|r: int| 0 <= r < body.len() implies safe_row(body[r]) by {
            assert(body[r] == t.rows[r + 1]);
            assert forall|c: int| 0 <= c < body[r].len() implies no_breaks(body[r][c]) by {
                assert(body[r][c] == t.rows[r + 1][c]);
            }
        }
        assert forall|r: int| 0 <= r < body.len() implies no_breaks(rendered_body(body, ws)[r]) by {
            assert(rendered_body(body, ws)[r] == render_row(body[r], ws));
            assert(safe_row(body[r]));
            lemma_render_row_no_breaks(body[r], ws);
        }
        assert(lines_ok(render(t)));
    }
}

} // verus!
