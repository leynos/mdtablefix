//! Rendering of a canonical table to Markdown lines.
//!
//! The renderer is the inverse of [`super::canonical_parse`]. Each row is
//! written as a leading pipe, a space, the payloads padded to the column's
//! display width, and a trailing pipe; the delimiter row between the header
//! and the body is written from the table's alignments. Every payload pipe is
//! escaped, so a payload can never open a new column.
//!
//! Column widths are measured on the *emitted* text — after escaping — and are
//! never smaller than three, the Markdown minimum. Padding is spaces appended
//! after the escaped payload, so padding is layout and never payload.

use super::{
    Align,
    Table,
    text::{StringExecFns, emitted_width, escape_payload, push_dashes, push_spaces},
};

/// Renders a canonical table as Markdown lines.
///
/// The output starts with the header row, then the delimiter row carrying the
/// table's alignments, then the remaining rows in order. An empty table renders
/// as no lines.
///
/// The table must be rectangular and carry one alignment per column; see
/// [`Table`] and [`super::canonical_repair`] for building one. Render and parse
/// are inverses on that domain.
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
///     ]
/// );
/// ```
#[must_use]
pub fn canonical_render(table: &Table) -> Vec<String> {
    if table.rows.is_empty() {
        return Vec::new();
    }
    let widths = column_widths(table);
    let out = vec![
        render_row(&table.rows[0], &widths),
        render_separator(&table.align, &widths),
    ];
    render_rows(&table.rows, &widths, 1, out)
}

/// Renders rows from `index`, appending to `out`.
fn render_rows(
    rows: &[Vec<String>],
    widths: &[usize],
    index: usize,
    out: Vec<String>,
) -> Vec<String> {
    if index >= rows.len() {
        out
    } else {
        let mut next = out;
        next.push(render_row(&rows[index], widths));
        render_rows(rows, widths, index + 1, next)
    }
}

/// Display widths of every column, in order.
fn column_widths(table: &Table) -> Vec<usize> { widths_from(table, 0, Vec::new()) }

/// Collects one width per column, from `column` onwards.
fn widths_from(table: &Table, column: usize, out: Vec<usize>) -> Vec<usize> {
    if column >= table.align.len() {
        out
    } else {
        let mut next = out;
        next.push(column_width(table, column));
        widths_from(table, column + 1, next)
    }
}

/// Width of one column: the widest emitted payload, but at least three.
fn column_width(table: &Table, column: usize) -> usize {
    let widest = widest_payload(&table.rows, column, 0, 0);
    if widest < 3 { 3 } else { widest }
}

/// Widest emitted payload in `column` from row `index`, against `best` so far.
fn widest_payload(rows: &[Vec<String>], column: usize, index: usize, best: usize) -> usize {
    if index >= rows.len() {
        best
    } else {
        let width = emitted_width(rows[index][column].as_str());
        let best = if width > best { width } else { best };
        widest_payload(rows, column, index + 1, best)
    }
}

/// Renders one row with its payloads padded to the column widths.
fn render_row(row: &[String], widths: &[usize]) -> String {
    render_cells(row, widths, 0, String::from_str("| "))
}

/// Renders cells from `index`, appending to `out`.
fn render_cells(row: &[String], widths: &[usize], index: usize, out: String) -> String {
    if index >= row.len() {
        out
    } else {
        let mut next = pad_payload(row[index].as_str(), widths[index], out);
        if index + 1 < row.len() {
            next.append(" | ");
        } else {
            next.append(" |");
        }
        render_cells(row, widths, index + 1, next)
    }
}

/// Appends one escaped payload and its padding spaces to `out`.
fn pad_payload(payload: &str, width: usize, out: String) -> String {
    let escaped = escape_payload(payload);
    let padding = width.saturating_sub(emitted_width(payload));
    let mut next = out;
    next.append(escaped.as_str());
    push_spaces(padding, next)
}

/// Renders the delimiter row for the supplied alignments.
fn render_separator(align: &[Align], widths: &[usize]) -> String {
    render_separator_cells(align, widths, 0, String::from_str("| "))
}

/// Renders delimiter cells from `index`, appending to `out`.
fn render_separator_cells(align: &[Align], widths: &[usize], index: usize, out: String) -> String {
    if index >= align.len() {
        out
    } else {
        let mut next = push_separator_cell(align[index], widths[index], out);
        if index + 1 < align.len() {
            next.append(" | ");
        } else {
            next.append(" |");
        }
        render_separator_cells(align, widths, index + 1, next)
    }
}

/// Appends one delimiter cell for `alignment` and `width` to `out`.
///
/// The cell always has `max(width, 3)` characters, so there is room for the
/// colons and at least one hyphen. The colon placement is the inverse of the
/// parser's alignment rule: a leading colon is left alignment, a trailing colon
/// is right alignment, both are centre, and neither is unspecified.
fn push_separator_cell(alignment: Align, width: usize, out: String) -> String {
    let dashes = if width < 3 { 3 } else { width };
    match alignment {
        Align::None => push_dashes(dashes, out),
        Align::Left => {
            let mut next = out;
            next.append(":");
            push_dashes(dashes - 1, next)
        }
        Align::Right => {
            let mut next = push_dashes(dashes - 1, out);
            next.append(":");
            next
        }
        Align::Center => {
            let mut next = out;
            next.append(":");
            let mut middle = push_dashes(dashes - 2, next);
            middle.append(":");
            middle
        }
    }
}
