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

use super::{
    Align,
    Table,
    parse::{alignments_of, parse_row},
    text::{StrSliceExecFns, StringExecFns, remove_line_breaks, trim_spaces},
};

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
/// assert_eq!(table.align, vec![Align::None, Align::Right]);
/// assert_eq!(table.rows.len(), 3);
/// assert_eq!(table.rows[2], vec!["lone".to_string(), String::new()]);
/// ```
#[must_use]
pub fn canonical_repair(lines: &[String]) -> Table {
    let sanitized = sanitize_lines(lines, 0, Vec::new());
    let kept = drop_empty_rows(&sanitized, 0, Vec::new());
    let (body, found) = take_alignment(kept, 0, Vec::new(), None);
    let columns = columns_of(&body, found.as_deref());
    let align = pad_align(found.unwrap_or_default(), columns);
    let mut rows = pad_rows(&body, 0, columns, Vec::new());
    if rows.is_empty() {
        rows.push(blank_row(columns, Vec::new()));
    }
    Table { rows, align }
}

/// Parses and sanitizes every line into cells.
fn sanitize_lines(lines: &[String], index: usize, out: Vec<Vec<String>>) -> Vec<Vec<String>> {
    if index >= lines.len() {
        out
    } else {
        let cells = parse_row(lines[index].as_str());
        let mut next = out;
        next.push(sanitize_cells(&cells, 0, Vec::new()));
        sanitize_lines(lines, index + 1, next)
    }
}

/// Trims and de-line-breaks every cell of one row.
fn sanitize_cells(cells: &[String], index: usize, out: Vec<String>) -> Vec<String> {
    if index >= cells.len() {
        out
    } else {
        let cleared = remove_line_breaks(cells[index].as_str());
        let mut next = out;
        next.push(trim_spaces(cleared.as_str()));
        sanitize_cells(cells, index + 1, next)
    }
}

/// Drops rows whose every cell is empty.
fn drop_empty_rows(rows: &[Vec<String>], index: usize, out: Vec<Vec<String>>) -> Vec<Vec<String>> {
    if index >= rows.len() {
        out
    } else {
        let mut next = out;
        if !is_empty_row(&rows[index]) {
            next.push(copy_row(&rows[index], 0, Vec::new()));
        }
        drop_empty_rows(rows, index + 1, next)
    }
}

/// Reports whether every cell of `row` is empty.
fn is_empty_row(row: &[String]) -> bool { all_empty(row, 0) }

/// Reports whether `cells[index..]` are all empty.
fn all_empty(cells: &[String], index: usize) -> bool {
    if index >= cells.len() {
        true
    } else if cells[index].as_str().unicode_len() == 0 {
        all_empty(cells, index + 1)
    } else {
        false
    }
}

/// Takes the first delimiter row as alignments, keeping every other row.
fn take_alignment(
    rows: Vec<Vec<String>>,
    index: usize,
    kept: Vec<Vec<String>>,
    found: Option<Vec<Align>>,
) -> (Vec<Vec<String>>, Option<Vec<Align>>) {
    if index >= rows.len() {
        (kept, found)
    } else {
        let mut kept = kept;
        let mut found = found;
        match alignments_of(&rows[index]) {
            Some(align) if found.is_none() => found = Some(align),
            _ => kept.push(copy_row(&rows[index], 0, Vec::new())),
        }
        take_alignment(rows, index + 1, kept, found)
    }
}

/// Column count of the repaired table: the widest row, the alignment row, or
/// one, whichever is largest.
fn columns_of(rows: &[Vec<String>], align: Option<&[Align]>) -> usize {
    let widest = widest_row(rows, 0, 0);
    let alignments = match align {
        Some(values) => values.len(),
        None => 0,
    };
    let columns = if widest > alignments {
        widest
    } else {
        alignments
    };
    if columns == 0 { 1 } else { columns }
}

/// Length of the widest row from `index`, against `best` so far.
fn widest_row(rows: &[Vec<String>], index: usize, best: usize) -> usize {
    if index >= rows.len() {
        best
    } else {
        let len = rows[index].len();
        let best = if len > best { len } else { best };
        widest_row(rows, index + 1, best)
    }
}

/// Extends `align` with unspecified alignment until it has `columns` entries.
fn pad_align(align: Vec<Align>, columns: usize) -> Vec<Align> {
    if align.len() >= columns {
        align
    } else {
        // Compute the count before the move: argument evaluation would
        // otherwise borrow `align` after handing ownership to the callee.
        let missing = columns - align.len();
        push_default_align(align, missing)
    }
}

/// Appends `count` unspecified alignments to `align`.
fn push_default_align(align: Vec<Align>, count: usize) -> Vec<Align> {
    if count == 0 {
        align
    } else {
        let mut next = align;
        next.push(Align::None);
        push_default_align(next, count - 1)
    }
}

/// Pads every row to `columns` cells.
fn pad_rows(
    rows: &[Vec<String>],
    index: usize,
    columns: usize,
    out: Vec<Vec<String>>,
) -> Vec<Vec<String>> {
    if index >= rows.len() {
        out
    } else {
        let mut next = out;
        next.push(pad_row(&rows[index], columns));
        pad_rows(rows, index + 1, columns, next)
    }
}

/// Copies `row` and appends empty cells until it holds `columns` cells.
fn pad_row(row: &[String], columns: usize) -> Vec<String> {
    copy_cells(row, 0, columns, Vec::new())
}

/// Copies `row[index..]`, then appends empty cells up to `columns`.
fn copy_cells(row: &[String], index: usize, columns: usize, out: Vec<String>) -> Vec<String> {
    if out.len() >= columns {
        out
    } else if index < row.len() {
        let mut next = out;
        next.push(row[index].clone());
        copy_cells(row, index + 1, columns, next)
    } else {
        blank_row(columns, out)
    }
}

/// Appends empty cells to `out` until it holds `columns` cells.
fn blank_row(columns: usize, out: Vec<String>) -> Vec<String> {
    if out.len() >= columns {
        out
    } else {
        let mut next = out;
        next.push(String::from_str(""));
        blank_row(columns, next)
    }
}

/// Copies every cell of `row` into a new vector, from `index`.
fn copy_row(row: &[String], index: usize, out: Vec<String>) -> Vec<String> {
    if index >= row.len() {
        out
    } else {
        let mut next = out;
        next.push(row[index].clone());
        copy_row(row, index + 1, next)
    }
}
