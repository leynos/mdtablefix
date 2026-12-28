//! Rendering of a canonical table to Markdown lines.
//!
//! The renderer is the inverse of [`super::canonical_parse`]. Each row is
//! written as a leading pipe, a space, the payloads padded to the column's
//! display width, and a trailing pipe; the delimiter row between the header
//! and the body is written from the table's alignments. Every payload pipe is
//! escaped, so a payload can never open a new column.
//!
//! Column widths are measured on the *emitted* text — after escaping — and are
//! at least three, including any alignment colons. Padding is spaces appended
//! after the escaped payload, so padding is layout and never payload.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::{model::*, text_spec::*};
#[cfg(verus_keep_ghost)]
verus! { broadcast use vstd::seq_lib::group_seq_properties; }
use super::{
    Align,
    Table,
    display_width,
    text::{emitted_width, escape_payload, push_dashes, push_spaces},
};

verified_loop_function! {
    /// Measures the widest escaped payload, subject to the delimiter minimum.
    ///
    /// A column containing `"漢漢"` and `"a"` has width four. The reverse scan keeps the exact
    /// maximum of the suffix already visited.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the reverse scan stays in range and every row has this column")]
    fn column_width(rows: &[Vec<String>], column: usize) -> usize;
    requires(
        forall|r: int| 0 <= r < rows@.len() ==> column < rows@[r]@.len(),
    );
    ensures(out =>
        out as nat == widest(rows_view(rows@), column as int),
    );
    before {
        let mut index = rows.len();
        let mut best = 3;
    }
    while (index > 0) invariant(
        0 <= index <= rows.len(),
        best as nat == widest(rows_view(rows@).skip(index as int), column as int),
        forall|r: int| 0 <= r < rows@.len() ==> column < rows@[r]@.len(),
    ) decreases(index) {
        index -= 1;
        let measured = emitted_width(rows[index][column].as_str());
        if measured > best {
            best = measured;
        }
    }
    proof_loop {
        assert(rows_view(rows@).skip(index as int).drop_first() =~= rows_view(rows@).skip(
            index as int + 1,
        ));
    }
    proof_after {
        assert(rows_view(rows@).skip(0) =~= rows_view(rows@));
    }
    after {
        best
    }
}

verified_loop_function! {
    /// Derives one display width for each column.
    ///
    /// A two-column table produces two widths in column order. Each width is derived from
    /// escaped payloads independently.
    fn column_widths(table: &Table) -> Vec<usize>;
    requires(
        wf(table@),
    );
    ensures(out =>
        out@.len() == table.align@.len(),
        forall|c: int| 0 <= c < out@.len() ==> out@[c] as nat == widths(table@)[c],
        forall|r: int| 0 <= r < table.rows@.len() ==> table.rows@[r]@.len() == out@.len(),
    );
    before {
        let mut out = Vec::new();
        let mut index = 0;
    }
    ghost_before {
        proof {
            assert forall|r: int| 0 <= r < table.rows@.len() implies table.rows@[r]@.len()
                == table.align@.len() by {
                assert(table@.rows[r] == row_view(table.rows@[r]@));
            }
        }
    }
    while (index < table.align.len()) invariant(
        wf(table@),
        0 <= index <= table.align.len(),
        out.len() == index,
        forall|r: int| 0 <= r < table.rows@.len() ==> table.rows@[r]@.len() == table.align@.len(),
        forall|c: int| 0 <= c < out@.len() ==> out@[c] as nat == widths(table@)[c],
    ) decreases(table.align.len() - index) {
        out.push(column_width(&table.rows, index));
        index += 1;
    }
    after {
        out
    }
}

verified_kernel_function! {
    /// Appends the escaped payload and exactly its computed layout padding.
    ///
    /// `pad_payload("|", 3)` returns `"\\| "`. The emitted pipe escape is measured before
    /// spaces are appended.
    fn pad_payload(payload: &str, w: usize) -> String;
    ensures(out =>
        out@ == padded(payload@, w as nat),
    );
    {
        let escaped = escape_payload(payload);
        let measured = display_width(escaped.as_str());
        let padding = w.saturating_sub(measured);
        push_spaces(padding, escaped)
    }
}

verified_loop_function! {
    /// Renders a row without making payload pipes structural.
    ///
    /// The row `["a"]` with width `[3]` renders as `"| a |"`. The suffix invariant preserves
    /// every remaining cell boundary.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop guard and equal lengths bound both cell and width")]
    fn render_row(row: &[String], ws: &[usize]) -> String;
    requires(
        row@.len() == ws@.len(),
    );
    ensures(out =>
        out@ == super::model::render_row(row_view(row@), ws@.map(|i: int, w: usize| w as nat)),
    );
    before {
        let mut out = "| ".to_owned();
        let mut index = 0;
    }
    ghost_before {
        proof {
            reveal_strlit("| ");
            assert(row_view(row@).skip(0) =~= row_view(row@));
            assert(ws@.skip(0) =~= ws@);
        }
    }
    while (index < row.len()) invariant(
        0 <= index <= row.len(),
        row@.len() == ws@.len(),
        out@ + row_tail(
            row_view(row@).skip(index as int),
            ws@.skip(index as int).map(|i: int, w: usize| w as nat),
        ) == super::model::render_row(row_view(row@), ws@.map(|i: int, w: usize| w as nat)),
    ) decreases(row.len() - index) {
        let payload = pad_payload(row[index].as_str(), ws[index]);
        out.push_str(payload.as_str());
        if index + 1 < row.len() {
            out.push_str(" | ");
        } else {
            out.push_str(" |");
        }
        index += 1;
    }
    ghost_loop {
        let ghost previous_out = out@;
        let ghost previous_index = index;
    }
    proof_loop {
        reveal_strlit(" | ");
        reveal_strlit(" |");
        let cells = row_view(row@).skip(previous_index as int);
        let widths = ws@.skip(previous_index as int).map(|i: int, w: usize| w as nat);
        assert(cells[0] == row@[previous_index as int]@);
        assert(cells.drop_first() =~= row_view(row@).skip(index as int));
        assert(widths.drop_first() =~= ws@.skip(index as int).map(|i: int, w: usize| w as nat));
        if index < row.len() {
            assert(out@ == previous_out + padded(cells[0], widths[0]) + seq![' ', '|', ' ']);
        } else {
            assert(out@ == previous_out + padded(cells[0], widths[0]) + seq![' ', '|']);
        }
        assert(out@ + row_tail(
            row_view(row@).skip(index as int),
            ws@.skip(index as int).map(|i: int, w: usize| w as nat),
        ) =~= previous_out + row_tail(cells, widths));
    }
    after {
        out
    }
}

verified_kernel_function! {
    /// Encodes the delimiter's four colon placements at a deterministic width.
    ///
    /// `separator_cell(Align::Center, 3)` returns `":-:"`. The minimum leaves room for both
    /// colons and a hyphen.
    fn separator_cell(a: Align, w: usize) -> String;
    ensures(out =>
        out@ == separator(a, w as nat),
    );
    before {

    }
    proof_after {
        reveal_strlit("");
        reveal_strlit(":");
    }
    after {
        let n = if w < 3 { 3 } else { w };
        match a {
            Align::None => push_dashes(n, String::new()),
            Align::Left => push_dashes(n - 1, ":".to_owned()),
            Align::Right => {
                let mut out = push_dashes(n - 1, String::new());
                out.push(':');
                out
            }
            Align::Center => {
                let mut out = push_dashes(n - 2, ":".to_owned());
                out.push(':');
                out
            }
        }
    }
}

verified_loop_function! {
    /// Renders the distinguished delimiter row from column alignments.
    ///
    /// Right alignment at width three renders as `"| --: |"`. Marker placement is independent
    /// of payload spelling.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop guard and equal lengths bound alignment and width")]
    fn render_separator(align: &[Align], ws: &[usize]) -> String;
    requires(
        align@.len() == ws@.len(),
    );
    ensures(out =>
        out@ == super::model::render_separator(align@, ws@.map(|i: int, w: usize| w as nat)),
    );
    before {
        let mut out = "| ".to_owned();
        let mut index = 0;
    }
    ghost_before {
        proof {
            reveal_strlit("| ");
            assert(align@.skip(0) =~= align@);
            assert(ws@.skip(0) =~= ws@);
        }
    }
    while (index < align.len()) invariant(
        0 <= index <= align.len(),
        align@.len() == ws@.len(),
        out@ + separator_tail(
            align@.skip(index as int),
            ws@.skip(index as int).map(|i: int, w: usize| w as nat),
        ) == super::model::render_separator(align@, ws@.map(|i: int, w: usize| w as nat)),
    ) decreases(align.len() - index) {
        let cell = separator_cell(align[index], ws[index]);
        out.push_str(cell.as_str());
        if index + 1 < align.len() {
            out.push_str(" | ");
        } else {
            out.push_str(" |");
        }
        index += 1;
    }
    ghost_loop {
        let ghost previous_out = out@;
        let ghost previous_index = index;
    }
    proof_loop {
        reveal_strlit(" | ");
        reveal_strlit(" |");
        let values = align@.skip(previous_index as int);
        let widths = ws@.skip(previous_index as int).map(|i: int, w: usize| w as nat);
        assert(values.drop_first() =~= align@.skip(index as int));
        assert(widths.drop_first() =~= ws@.skip(index as int).map(|i: int, w: usize| w as nat));
        if index < align.len() {
            assert(out@ == previous_out + separator(values[0], widths[0]) + seq![' ', '|', ' ']);
        } else {
            assert(out@ == previous_out + separator(values[0], widths[0]) + seq![' ', '|']);
        }
        assert(out@ + separator_tail(
            align@.skip(index as int),
            ws@.skip(index as int).map(|i: int, w: usize| w as nat),
        ) =~= previous_out + separator_tail(values, widths));
    }
    after {
        out
    }
}

verified_loop_function! {
    /// Renders a canonical table as Markdown lines.
    ///
    /// The round-trip guarantee requires a header, at least one column, and
    /// rectangular rows with one alignment per column. Each payload must satisfy
    /// the normalization rules on [`Table`]. The delimiter follows the header.
    /// Use [`super::canonical_repair`] to normalize arbitrary source lines.
    ///
    /// An empty row vector yields no lines and lies outside that guarantee.
    ///
    /// # Panics
    ///
    /// A malformed table with mismatched row and alignment lengths can cause
    /// indexing to fail.
    ///
    /// # Examples
    ///
    /// ```
    /// use mdtablefix::table::canonical::{Align, Table, canonical_render};
    ///
    /// let table = Table {
    ///     rows: vec![
    ///         vec!["Name".to_string(), "Value".to_string()],
    ///         vec!["alpha".to_string(), "1 | 2".to_string()],
    ///     ],
    ///     align: vec![Align::None, Align::Right],
    /// };
    /// assert_eq!(
    ///     canonical_render(&table),
    ///     vec![
    ///         "| Name  | Value  |".to_string(),
    ///         "| ----- | -----: |".to_string(),
    ///         "| alpha | 1 \\| 2 |".to_string(),
    ///     ],
    ///     "rendering must escape pipes and pad each column",
    /// );
    /// ```
    #[expect(clippy::indexing_slicing, reason = "Verus proves the empty guard and loop bound protect header and body reads")]
    pub fn canonical_render(table: &Table) -> Vec<String>;
    requires(
        wf(table@),
    );
    ensures(out =>
        strings_view(out@) == render(table@),
    );
    before {
        if table.rows.is_empty() {
            return Vec::new();
        }
        let ws = column_widths(table);
        let mut out = Vec::new();
        out.push(render_row(&table.rows[0], &ws));
        out.push(render_separator(&table.align, &ws));
        let mut index = 1;
    }
    ghost_before {
        proof {
            assert(ws@.map(|i: int, w: usize| w as nat) =~= widths(table@));
        }
    }
    while (index < table.rows.len()) invariant(
        wf(table@),
        1 <= index <= table.rows.len(),
        out.len() == index + 1,
        ws.len() == table.align.len(),
        forall|r: int| 0 <= r < table.rows@.len() ==> table.rows@[r]@.len() == ws.len(),
        ws@.map(|i: int, w: usize| w as nat) == widths(table@),
        out@[0]@ == super::model::render_row(table@.rows[0], widths(table@)),
        out@[1]@ == super::model::render_separator(table@.align, widths(table@)),
        forall|r: int|
            2 <= r < out.len() ==> out@[r]@ == super::model::render_row(
                table@.rows[r - 1],
                widths(table@),
            ),
    ) decreases(table.rows.len() - index) {
        out.push(render_row(&table.rows[index], &ws));
        index += 1;
    }
    proof_loop {
        assert(row_view(table.rows@[index as int - 1]@) == table@.rows[index as int - 1]);
    }
    proof_after {
        assert(strings_view(out@) =~= render(table@));
    }
    after {
        out
    }
}
