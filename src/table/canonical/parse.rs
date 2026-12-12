//! Parsing of Markdown lines back into a canonical table.
//!
//! The parser is the inverse of [`super::canonical_render`], not a general
//! Markdown table reader. Its delimiter row is the second line by position,
//! because that is where the renderer writes it; a candidate whose second line
//! is not a delimiter row, whose rows disagree on column count, or that has
//! fewer than two lines is not a rendered canonical table and yields `None`.
//!
//! Cells are split on unescaped pipes only. A backslash escapes exactly the
//! pipe that follows it, matching the renderer's escape, so a payload written
//! with `\|` returns to a literal pipe instead of opening a column. Each cell
//! is then trimmed of ASCII spaces, which removes layout padding and nothing
//! else.

use super::{
    Align,
    Table,
    text::{
        StrSliceExecFns,
        StringExecFns,
        skip_leading_spaces,
        skip_trailing_spaces,
        trim_spaces,
    },
};

/// Parses Markdown lines as a canonical table.
///
/// Returns `None` when the lines are not the rendering of a canonical table.
/// The renderer's own precondition is not re-checked: a payload that has
/// leading or trailing spaces, or the second line not being a delimiter row,
/// all surface as `None` or as a different table.
///
/// # Examples
///
/// ```
/// use mdtablefix::table::canonical::{Align, canonical_parse};
///
/// let lines = vec![
///     "| A | B   |".to_string(),
///     "| - | --- |".to_string(),
///     "| 1 | x   |".to_string(),
/// ];
/// let table = canonical_parse(&lines).expect("the lines are a canonical table");
/// assert_eq!(table.align, vec![Align::None, Align::None]);
/// assert_eq!(table.rows[1], vec!["1".to_string(), "x".to_string()]);
/// ```
///
/// A row of a different width is rejected:
///
/// ```
/// use mdtablefix::table::canonical::canonical_parse;
///
/// let lines = vec![
///     "| A | B |".to_string(),
///     "| - | - |".to_string(),
///     "| 1 |".to_string(),
/// ];
/// assert!(canonical_parse(&lines).is_none());
/// ```
#[must_use]
pub fn canonical_parse(lines: &[String]) -> Option<Table> {
    if lines.len() < 2 {
        return None;
    }
    let header = parse_row(lines[0].as_str());
    let align = parse_alignment_row(lines[1].as_str())?;
    if header.len() != align.len() {
        return None;
    }
    let rows = parse_body(lines, 2, align.len(), vec![header])?;
    Some(Table { rows, align })
}

/// Parses body lines from `index`, appending to `rows`.
fn parse_body(
    lines: &[String],
    index: usize,
    columns: usize,
    rows: Vec<Vec<String>>,
) -> Option<Vec<Vec<String>>> {
    if index >= lines.len() {
        Some(rows)
    } else {
        let cells = parse_row(lines[index].as_str());
        if cells.len() == columns {
            let mut next = rows;
            next.push(cells);
            parse_body(lines, index + 1, columns, next)
        } else {
            None
        }
    }
}

/// Parses the delimiter row into one alignment per column.
fn parse_alignment_row(line: &str) -> Option<Vec<Align>> {
    align_cells(&parse_row(line), 0, Vec::new())
}

/// Reads every cell of `cells` as an alignment, or `None` if one is not.
///
/// Repair uses this to recognise a delimiter row among arbitrary input; the
/// round trip itself reaches the same rule through [`alignment_of`].
pub(super) fn alignments_of(cells: &[String]) -> Option<Vec<Align>> {
    align_cells(cells, 0, Vec::new())
}

/// Reads alignments from `cells` from `index`, appending to `out`.
fn align_cells(cells: &[String], index: usize, out: Vec<Align>) -> Option<Vec<Align>> {
    if index >= cells.len() {
        Some(out)
    } else {
        let alignment = alignment_of(cells[index].as_str())?;
        let mut next = out;
        next.push(alignment);
        align_cells(cells, index + 1, next)
    }
}

/// Reads one delimiter cell, or `None` when it is not a delimiter cell.
///
/// A delimiter cell is an optional leading colon, one or more hyphens, and an
/// optional trailing colon. A lone `:` or `::` is not: there must be at least
/// one hyphen between the colons.
fn alignment_of(cell: &str) -> Option<Align> {
    let len = cell.unicode_len();
    let starts = len > 0 && cell.get_char(0) == ':';
    let ends = len > 0 && cell.get_char(len - 1) == ':';
    let from = usize::from(starts);
    let to = if ends && len > from { len - 1 } else { len };
    if to <= from || !has_only_hyphens(cell, from, to) {
        return None;
    }
    match (starts, ends) {
        (false, false) => Some(Align::None),
        (true, false) => Some(Align::Left),
        (false, true) => Some(Align::Right),
        (true, true) => Some(Align::Center),
    }
}

/// Reports whether `cell[from..to]` is a non-empty run of hyphens.
fn has_only_hyphens(cell: &str, index: usize, end: usize) -> bool {
    if index >= end {
        true
    } else if cell.get_char(index) == '-' {
        has_only_hyphens(cell, index + 1, end)
    } else {
        false
    }
}

/// Splits one line into unescaped, trimmed cells.
///
/// One leading pipe and one trailing unescaped pipe are structural and are
/// removed. Everything between is split on unescaped pipes, and each segment
/// has `\|` reduced to `|` before being trimmed. This is the parser's half of
/// the renderer's escape: it reads back exactly what [`super::canonical_render`]
/// wrote.
pub(super) fn parse_row(line: &str) -> Vec<String> {
    let len = line.unicode_len();
    let start = skip_leading_spaces(line, 0, len);
    let end = skip_trailing_spaces(line, start, len);
    let start = if start < end && line.get_char(start) == '|' {
        start + 1
    } else {
        start
    };
    let end = if start < end && line.get_char(end - 1) == '|' && !is_escaped(line, start, end - 1) {
        end - 1
    } else {
        end
    };
    split_cells(line, start, end, String::from_str(""), Vec::new())
}

/// Splits `line[start..end]` into cells, appending to `cells`.
fn split_cells(
    line: &str,
    index: usize,
    end: usize,
    current: String,
    cells: Vec<String>,
) -> Vec<String> {
    if index >= end {
        let mut out = cells;
        out.push(trim_spaces(current.as_str()));
        out
    } else if line.get_char(index) == '\\' && index + 1 < end && line.get_char(index + 1) == '|' {
        let mut next = current;
        next.append("|");
        split_cells(line, index + 2, end, next, cells)
    } else if line.get_char(index) == '|' {
        let mut out = cells;
        out.push(trim_spaces(current.as_str()));
        split_cells(line, index + 1, end, String::from_str(""), out)
    } else {
        let mut next = current;
        next.append(line.substring_char(index, index + 1));
        split_cells(line, index + 1, end, next, cells)
    }
}

/// Reports whether the character at `index` is escaped by a preceding `\`.
fn is_escaped(line: &str, start: usize, index: usize) -> bool {
    backslash_run(line, start, index) % 2 == 1
}

/// Number of consecutive backslashes immediately before `index`.
fn backslash_run(line: &str, start: usize, index: usize) -> usize {
    if index <= start {
        0
    } else if line.get_char(index - 1) == '\\' {
        1 + backslash_run(line, start, index - 1)
    } else {
        0
    }
}
