//! Recovery of a well-formed canonical table from arbitrary lines.
//!
//! Repair is deliberately outside the round-trip theorem. The theorem covers
//! tables that already satisfy the canonical shape; repair is the bridge from
//! whatever a caller has — uneven rows, padding, a stray delimiter row, a
//! payload still carrying a line break — to a table the theorem then applies
//! to. Its only stated guarantee is that its result is well formed.
//!
//! The policy is fixed and simple:
//!
//! - every line is split into cells, trimmed of ASCII spaces, and stripped of line breaks;
//! - rows whose cells are all empty are dropped;
//! - the first delimiter row becomes the table's alignment row and is removed from the rows;
//! - every row is padded with empty cells to the widest row, at least one column wide;
//! - missing alignments default to unspecified.
//!
//! Repair never guesses content: it only removes layout and adds empty cells.
//!
//! The proof establishes `wf` for the recovered result. A precise policy
//! specification is required before repair can enter the round-trip theorem.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::{model::*, normalize_lemmas::*};
#[cfg(verus_keep_ghost)]
verus! {broadcast use vstd::seq_lib::group_seq_properties;}
use super::{
    Align,
    Table,
    parse::{alignments_of, parse_row},
    text::trim_spaces,
};

verified_loop_function! {
    /// Drops line breaks without substituting in-band parser sentinels.
    ///
    /// `remove_line_breaks("a\r\nb")` returns `"ab"`. All other characters retain their order.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop bounds both reads by the character count")]
    fn remove_line_breaks(text: &str) -> String;
    ensures(out =>
        out@ == filter_breaks(text@),
    );
    before {
        let mut out = String::new();
        let mut index = 0;
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len();
    }
    ghost_before {
        proof {
            reveal_strlit("");
            assert(text@.skip(0) =~= text@);
        }
    }
    while (index < len) invariant(
        0 <= index <= len,
        len == text@.len(),
        chars@ == text@,
        out@ + filter_breaks(text@.skip(index as int)) == filter_breaks(text@),
    ) decreases(len - index) {
        let c = chars[index];
        if c != '\n' && c != '\r' {
            out.push(chars[index]);
        }
        index += 1;
    }
    proof_loop {
        lemma_filter_step(text@.skip(index as int - 1));
        assert(text@.skip(index as int - 1).drop_first() =~= text@.skip(index as int));
    }
    proof_after {
        lemma_filter_step(text@.skip(index as int));
    }
    after {
        out
    }
}

verified_loop_function! {
    /// Normalizes every cell before it enters the recovered table.
    ///
    /// Cells `" a\n "` and `" b "` become `"a"` and `"b"`. Line breaks are removed before edge
    /// padding is trimmed.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the scan stays within the input cell sequence")]
    fn sanitize_cells(cells: &[String]) -> Vec<String>;
    ensures(out =>
        out.len() == cells.len(),
        forall|i: int| 0 <= i < out.len() ==> payload_wf(out@[i]@),
    );
    before {
        let mut out: Vec<String> = Vec::new();
        let mut index = 0;
    }
    while (index < cells.len()) invariant(
        0 <= index <= cells.len(),
        out.len() == index,
        forall|i: int| 0 <= i < out.len() ==> payload_wf(out@[i]@),
    ) decreases(cells.len() - index) {
        let cleared = remove_line_breaks(cells[index].as_str());
        let normalized = trim_spaces(cleared.as_str());
        canonical_proof! {lemma_normalize(cells@[index as int]@);}
        out.push(normalized);
        index += 1;
    }
    after {
        out
    }
}

verified_loop_function! {
    /// Recognizes rows with no remaining content after normalization.
    ///
    /// A row of two empty cells is empty. The scan stops at the first remaining payload.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop reads only indices below the row length")]
    fn is_empty_row(row: &[String]) -> bool;
    ensures(out =>
        out == (forall|i: int| 0 <= i < row.len() ==> row@[i]@.len() == 0),
    );
    before {
        let mut index = 0;
    }
    while (index < row.len()) invariant(
        0 <= index <= row.len(),
        forall|i: int| 0 <= i < index ==> row@[i]@.len() == 0,
    ) decreases(row.len() - index) {
        if !row[index].is_empty() {
            return false;
        }
        index += 1;
    }
    after {
        true
    }
}

verified_loop_function! {
    /// Recovers rows and the first delimiter while retaining a rectangularization bound.
    ///
    /// For `"a | b"` followed by `"--- | ---:"`, recovery retains one row, two alignments and a
    /// two-column bound.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the scan bounds each read by the raw line count")]
    fn recover_rows(raw: &[String]) -> (Vec<Vec<String>>, Vec<Align>, usize);
    ensures(result =>
        result.2 >= 1,
        result.1.len() <= result.2,
        forall|r: int|
            0 <= r < result.0.len() ==> result.0@[r].len() <= result.2 && forall|c: int|
                0 <= c < result.0@[r].len() ==> payload_wf(result.0@[r]@[c]@),
    );
    before {
        let mut rows: Vec<Vec<String>> = Vec::new();
        let mut align = Vec::new();
        let mut has_alignment = false;
        let mut columns = 1;
        let mut index = 0;
    }
    while (index < raw.len()) invariant(
        0 <= index <= raw.len(),
        columns >= 1,
        align.len() <= columns,
        forall|r: int|
            0 <= r < rows.len() ==> rows@[r].len() <= columns && forall|c: int|
                0 <= c < rows@[r].len() ==> payload_wf(rows@[r]@[c]@),
    ) decreases(raw.len() - index) {
        let parsed = parse_row(raw[index].as_str());
        let row = sanitize_cells(&parsed);
        if !is_empty_row(&row) {
            columns = columns.max(row.len());
            match alignments_of(&row) {
                Some(values) if !has_alignment => {
                    align = values;
                    has_alignment = true;
                }
                _ => rows.push(row),
            }
        }
        index += 1;
    }
    after {
        (rows, align, columns)
    }
}

verified_loop_function! {
    /// Extends one row with empty payloads to the recovered column count.
    ///
    /// The row `["a"]` padded to two columns becomes `["a", ""]`. Existing normalized payloads
    /// retain their positions.
    fn pad_row(mut row: Vec<String>, columns: usize) -> Vec<String>;
    requires(
        row.len() <= columns,
        forall|i: int| 0 <= i < row.len() ==> payload_wf(row@[i]@),
    );
    ensures(out =>
        out.len() == columns,
        forall|i: int| 0 <= i < out.len() ==> payload_wf(out@[i]@),
    );
    before {

    }
    while (row.len()<columns) invariant(
        row.len() <= columns,
        forall|i: int| 0 <= i < row.len() ==> payload_wf(row@[i]@),
    ) decreases(columns - row.len()) {
        row.push(String::new());
    }
    proof_loop {
        reveal_strlit("");
    }
    after {
        row
    }
}

verified_loop_function! {
    /// Pads one alignment value per recovered column.
    ///
    /// One left alignment padded to two columns becomes left followed by unspecified.
    fn pad_align(mut align: Vec<Align>, columns: usize) -> Vec<Align>;
    requires(
        align.len() <= columns,
    );
    ensures(out =>
        out.len() == columns,
    );
    before {

    }
    while (align.len()<columns) invariant(
        align.len() <= columns,
    ) decreases(columns - align.len()) {
        align.push(Align::None);
    }
    after {
        align
    }
}

verified_loop_function! {
    /// Pads all rows and provides an empty header when recovery found no content.
    ///
    /// No recovered rows at one column produce one empty header cell. Every returned row has
    /// the same column count.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop bounds each read by the recovered row count")]
    fn rectangular_rows(rows: Vec<Vec<String>>, columns: usize) -> Vec<Vec<String>>;
    requires(
        columns >= 1,
        forall|r: int|
            0 <= r < rows.len() ==> rows@[r].len() <= columns && forall|c: int|
                0 <= c < rows@[r].len() ==> payload_wf(rows@[r]@[c]@),
    );
    ensures(out =>
        out.len() > 0,
        forall|r: int|
            0 <= r < out.len() ==> out@[r].len() == columns && forall|c: int|
                0 <= c < out@[r].len() ==> payload_wf(out@[r]@[c]@),
    );
    before {
        let mut out: Vec<Vec<String>> = Vec::new();
        let mut index = 0;
    }
    while (index < rows.len()) invariant(
        0 <= index <= rows.len(),
        out.len() == index,
        columns >= 1,
        forall|r: int|
            0 <= r < rows.len() ==> rows@[r].len() <= columns && forall|c: int|
                0 <= c < rows@[r].len() ==> payload_wf(rows@[r]@[c]@),
        forall|r: int|
            0 <= r < out.len() ==> out@[r].len() == columns && forall|c: int|
                0 <= c < out@[r].len() ==> payload_wf(out@[r]@[c]@),
    ) decreases(rows.len() - index) {
        out.push(pad_row(rows[index].clone(), columns));
        index += 1;
    }
    after {
        if out.is_empty() {
            out.push(pad_row(Vec::new(), columns));
        }
        out
    }
}

verified_kernel_function! {
    /// Builds a well-formed canonical table from arbitrary lines.
    ///
    /// The result always has at least one row and at least one column, one
    /// alignment per column, and rectangular rows whose payloads carry neither
    /// leading or trailing spaces nor line breaks. Applying
    /// [`super::canonical_render`] to the result therefore produces a table that
    /// [`super::canonical_parse`] reads back unchanged.
    ///
    /// # Examples
    ///
    /// ```
    /// use mdtablefix::table::canonical::{Align, canonical_repair};
    ///
    /// let lines = vec![
    ///     "  Name | Value  ".to_string(),
    ///     " --- | ---: ".to_string(),
    ///     " alpha | 1 ".to_string(),
    ///     " lone ".to_string(),
    /// ];
    /// let table = canonical_repair(&lines);
    /// assert_eq!(
    ///     table.align,
    ///     vec![Align::None, Align::Right],
    ///     "repair must retain alignment"
    /// );
    /// assert_eq!(
    ///     table.rows.len(),
    ///     3,
    ///     "repair must keep all nonempty content rows"
    /// );
    /// assert_eq!(
    ///     table.rows[2],
    ///     vec!["lone".to_string(), String::new()],
    ///     "short rows must receive empty cells"
    /// );
    /// ```
    pub fn canonical_repair(raw: &[String]) -> Table;
    ensures(out =>
        wf(out@),
    );
    before {
        let (recovered, markers, columns) = recover_rows(raw);
        let align = pad_align(markers, columns);
        let rows = rectangular_rows(recovered, columns);
    }
    proof_after {

    }
    after {
        Table { rows, align }
    }
}
