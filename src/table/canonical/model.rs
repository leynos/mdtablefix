//! Defines the canonical table model and its render/parse specifications.
//!
//! `TableView`, `wf`, `width`, and the row, separator, render, and parse
//! functions describe the semantic values and deterministic emitted widths.
//! The executable adapters in the parent module are tied to these specs; the
//! lemma modules establish their local properties and compose them in
//! `theorem`.

use vstd::prelude::*;

use super::{Align, Table, text_spec::*};

verus! {

/// All semantic fields of an executable table, in document order.
pub struct TableView {
    /// Header and body payloads, with every character preserved.
    pub rows: Seq<Seq<Seq<char>>>,
    /// Alignment in the same column order as every content row.
    pub align: Seq<Align>,
}

/// Projects each cell's complete Unicode scalar sequence.
pub open spec fn row_view(row: Seq<String>) -> Seq<Seq<char>> {
    row.map(|i: int, s: String| s@)
}

/// Projects the full row and column structure without discarding payloads.
pub open spec fn rows_view(rows: Seq<Vec<String>>) -> Seq<Seq<Seq<char>>> {
    rows.map(|i: int, r: Vec<String>| row_view(r@))
}

/// Projects rendered source lines using the same string relationship.
pub open spec fn strings_view(lines: Seq<String>) -> Seq<Seq<char>> {
    row_view(lines)
}

impl View for Table {
    type V = TableView;

    open spec fn view(&self) -> TableView {
        TableView { rows: rows_view(self.rows@), align: self.align@ }
    }
}

/// Payload normalization removes edge ASCII spaces and physical line breaks.
pub open spec fn payload_wf(s: Seq<char>) -> bool {
    (s.len() == 0 || (s[0] != ' ' && s.last() != ' ')) && forall|i: int|
        0 <= i < s.len() ==> s[i] != '\n' && s[i] != '\r'
}

/// A table has a header, at least one column, and one alignment per column.
pub open spec fn wf(t: TableView) -> bool {
    t.rows.len() > 0 && t.align.len() > 0 && forall|r: int|
        0 <= r < t.rows.len() ==> t.rows[r].len() == t.align.len() && forall|c: int|
            0 <= c < t.rows[r].len() ==> payload_wf(t.rows[r][c])
}

/// Whole-string display width supplied by the single external adapter.
pub uninterp spec fn width(s: Seq<char>) -> nat;

/// Maximum emitted width of a column, including the separator minimum.
pub open spec fn widest(rows: Seq<Seq<Seq<char>>>, col: int) -> nat
    decreases rows.len(),
{
    if rows.len() == 0 {
        3
    } else {
        let w = width(escape(rows[0][col]));
        let tail = widest(rows.drop_first(), col);
        if w > tail {
            w
        } else {
            tail
        }
    }
}

/// Derives widths from content alone, with one result per alignment entry.
pub open spec fn widths(t: TableView) -> Seq<nat> {
    Seq::new(t.align.len(), |c: int| widest(t.rows, c))
}

/// Escaping precedes measurement, then the remaining width becomes spaces.
pub open spec fn padded(s: Seq<char>, w: nat) -> Seq<char> {
    escape(s) + spaces(
        if w >= width(escape(s)) {
            (w - width(escape(s))) as nat
        } else {
            0
        },
    )
}

/// Joins padded cells, including the mandatory space before each boundary.
pub open spec fn row_tail(row: Seq<Seq<char>>, ws: Seq<nat>) -> Seq<char>
    decreases row.len(),
{
    if row.len() == 0 {
        seq![]
    } else {
        padded(row[0], ws[0]) + if row.len() == 1 {
            seq![' ', '|']
        } else {
            seq![' ', '|', ' '] + row_tail(row.drop_first(), ws.drop_first())
        }
    }
}

/// Adds the opening border to a joined row.
pub open spec fn render_row(row: Seq<Seq<char>>, ws: Seq<nat>) -> Seq<char> {
    seq!['|', ' '] + row_tail(row, ws)
}

/// Delimiter material contains exactly the requested number of hyphens.
pub open spec fn dashes(n: nat) -> Seq<char> {
    Seq::new(n, |i: int| '-')
}

/// Encodes the four alignments with a width of at least three.
pub open spec fn separator(a: Align, w: nat) -> Seq<char> {
    let n = if w < 3 {
        3
    } else {
        w
    };
    match a {
        Align::None => dashes(n),
        Align::Left => seq![':'] + dashes((n - 1) as nat),
        Align::Right => dashes((n - 1) as nat) + seq![':'],
        Align::Center => seq![':'] + dashes((n - 2) as nat) + seq![':'],
    }
}

/// Joins delimiter cells using the same structural boundaries as content rows.
pub open spec fn separator_tail(a: Seq<Align>, ws: Seq<nat>) -> Seq<char>
    decreases a.len(),
{
    if a.len() == 0 {
        seq![]
    } else {
        separator(a[0], ws[0]) + if a.len() == 1 {
            seq![' ', '|']
        } else {
            seq![' ', '|', ' '] + separator_tail(a.drop_first(), ws.drop_first())
        }
    }
}

/// Adds the opening border to the distinguished delimiter row.
pub open spec fn render_separator(a: Seq<Align>, ws: Seq<nat>) -> Seq<char> {
    seq!['|', ' '] + separator_tail(a, ws)
}

/// Renders content rows without changing their order or their widths.
pub open spec fn rendered_body(rows: Seq<Seq<Seq<char>>>, ws: Seq<nat>) -> Seq<Seq<char>> {
    rows.map(|i: int, r: Seq<Seq<char>>| render_row(r, ws))
}

/// Places the delimiter after the header and retains all subsequent rows.
pub open spec fn render(t: TableView) -> Seq<Seq<char>> {
    if t.rows.len() == 0 {
        seq![]
    } else {
        let ws = widths(t);
        seq![render_row(t.rows[0], ws), render_separator(t.align, ws)] + rendered_body(
            t.rows.drop_first(),
            ws,
        )
    }
}

/// Removes optional border pipes according to the same escape rule as splitting.
pub open spec fn strip_borders(s: Seq<char>) -> Seq<char> {
    let left: int = if s.len() > 0 && s[0] == '|' {
        1
    } else {
        0
    };
    let right: int = if left < s.len() && s.last() == '|' && (s.len() - 1 <= left || s[s.len() - 2]
        != '\\') {
        s.len() - 1
    } else {
        s.len() as int
    };
    s.subrange(left, right)
}

/// Splits the trimmed interior and removes layout from each cell.
pub open spec fn parse_row(s: Seq<char>) -> Seq<Seq<char>> {
    split(strip_borders(trim(s)), seq![])
}

/// Reads an optional colon at each end of a nonempty hyphen run.
pub open spec fn alignment(s: Seq<char>) -> Option<Align> {
    let left: int = if s.len() > 0 && s[0] == ':' {
        1
    } else {
        0
    };
    let right: int = if s.len() > left && s.last() == ':' {
        s.len() - 1
    } else {
        s.len() as int
    };
    if right <= left || !(forall|i: int| left <= i < right ==> s[i] == '-') {
        None
    } else if left == 1 {
        if right < s.len() {
            Some(Align::Center)
        } else {
            Some(Align::Left)
        }
    } else {
        if right < s.len() {
            Some(Align::Right)
        } else {
            Some(Align::None)
        }
    }
}

/// Rejects a delimiter row containing even one non-delimiter cell.
pub open spec fn parse_alignments(cs: Seq<Seq<char>>) -> Option<Seq<Align>> {
    if forall|i: int| 0 <= i < cs.len() ==> alignment(cs[i]).is_some() {
        Some(cs.map(|i: int, s: Seq<char>| alignment(s).unwrap()))
    } else {
        None
    }
}

/// Drops the second line, whose role is the alignment delimiter.
pub open spec fn parsed_rows(lines: Seq<Seq<char>>) -> Seq<Seq<Seq<char>>> {
    seq![parse_row(lines[0])] + lines.skip(2).map(|i: int, s: Seq<char>| parse_row(s))
}

/// Source strings represent lines and therefore cannot contain CR or LF.
pub open spec fn lines_ok(lines: Seq<Seq<char>>) -> bool {
    forall|r: int|
        #![trigger lines[r]]
        0 <= r < lines.len() ==> forall|i: int|
            #![trigger lines[r][i]]
            0 <= i < lines[r].len() ==> lines[r][i] != '\n' && lines[r][i] != '\r'
}

/// Parses the positional delimiter and rejects ragged content rows.
pub open spec fn parse(lines: Seq<Seq<char>>) -> Option<TableView> {
    if lines.len() < 2 || !lines_ok(lines) {
        None
    } else {
        match parse_alignments(parse_row(lines[1])) {
            None => None,
            Some(align) => {
                let rows = parsed_rows(lines);
                if forall|r: int| 0 <= r < rows.len() ==> rows[r].len() == align.len() {
                    Some(TableView { rows, align })
                } else {
                    None
                }
            },
        }
    }
}

} // verus!
