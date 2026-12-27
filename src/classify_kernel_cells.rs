//! Verified cell and cell-sequence grammar for structural table delimiters.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

use super::{all_equal, trim_range};

verified_loop_function! {
/// Reports whether each cell in a pipe-separated range is a delimiter cell.
pub(super) fn table_cells_are_delimiters(chars: &[char], start: usize, end: usize) -> bool;
requires(start <= end <= chars@.len());
ensures(result => result == crate::spec_table_cells(chars@, start as int, start as int, end as int));
before {
    let mut cell_start = start;
    let mut cursor = start;
}
while (cursor < end) invariant(
    start <= cell_start <= cursor <= end <= chars@.len(),
    crate::spec_table_cells(chars@, start as int, start as int, end as int) ==
        crate::spec_table_cells(chars@, cell_start as int, cursor as int, end as int),
) decreases(end - cursor) {
    if chars[cursor] == '|' {
        if !is_table_delimiter_cell(chars, cell_start, cursor) {
            return false;
        }
        cell_start = cursor + 1;
    }
    cursor += 1;
}
after { is_table_delimiter_cell(chars, cell_start, end) }
}

verified_kernel_function! {
/// Reports whether one bounded table cell contains a valid alignment marker.
fn is_table_delimiter_cell(chars: &[char], start: usize, end: usize) -> bool;
requires(start <= end <= chars@.len());
ensures(result => result == crate::spec_table_cell(chars@, start as int, end as int));
{
    let (mut first, mut last) = trim_range(chars, start, end);
    if first < last && chars[first] == ':' {
        first += 1;
    }
    if first < last && chars[last - 1] == ':' {
        last -= 1;
    }
    first < last && all_equal(chars, first, last, '-')
}
}
