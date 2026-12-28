//! Defines the delimiter-cell grammar used to decode canonical alignments.
//!
//! The executable helpers recognize separator cells and validate a complete
//! delimiter row. The ghost predicates and lemmas connect that grammar to
//! `model::alignment` and `model::parse_alignments`, which the parent `parse`
//! module uses to preserve each column's alignment tag.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::super::model::{alignment, parse_alignments, row_view};
#[cfg(verus_keep_ghost)]
verus! { broadcast use vstd::seq_lib::group_seq_properties; }
use super::super::Align;

verified_loop_function! {
    /// Checks the hyphen run of one delimiter cell.
    ///
    /// The range `1..3` of `":--"` is accepted. Previously visited characters remain hyphens
    /// throughout the scan.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the scan index is below end, bounded by the cell length")]
    fn has_only_hyphens(cell: &[char], start: usize, end: usize) -> bool;
    requires(
        start <= end <= cell@.len(),
    );
    ensures(out =>
        out == (forall|i: int| start <= i < end ==> cell@[i] == '-'),
    );
    before {
        let mut index = start;
    }
    while (index < end) invariant(
        start <= index <= end <= cell@.len(),
        forall|i: int| start <= i < index ==> cell@[i] == '-',
    ) decreases(end - index) {
        if cell[index] != '-' {
            return false;
        }
        index += 1;
    }
    after {
        true
    }
}

verified_kernel_function! {
    /// Recovers exactly the leading and trailing colon alignment markers.
    ///
    /// `alignment_of(":--")` is left alignment. A delimiter must retain at least one hyphen
    /// between optional colons.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the trailing colon check first excludes zero length")]
    fn alignment_of(cell: &str) -> Option<Align>;
    ensures(out =>
        out == alignment(cell@),
    );
    {
        let chars: Vec<char> = cell.chars().collect();
        let len = chars.len();
        let from = match chars.first() { Some(':') => 1, _ => 0 };
        let has_leading_colon = from != 0;
        let has_trailing_colon = len > 0 && chars[len - 1] == ':';
        let to = if has_trailing_colon && len > from { len - 1 } else { len };
        if to <= from || !has_only_hyphens(&chars, from, to) {
            return None;
        }
        match (has_leading_colon, has_trailing_colon) {
            (false, false) => Some(Align::None),
            (true, false) => Some(Align::Left),
            (false, true) => Some(Align::Right),
            (true, true) => Some(Align::Center),
        }
    }
}

verified_loop_function! {
    /// Reads one alignment per delimiter cell, rejecting other payloads.
    ///
    /// Cells `"---"` and `":-:"` produce unspecified and centred alignments. A non-delimiter
    /// cell rejects the entire alignment row.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop visits only existing delimiter cells")]
    pub(in super::super) fn alignments_of(cells: &[String]) -> Option<Vec<Align>>;
    ensures(out =>
        match out {
            Some(values) => parse_alignments(row_view(cells@)) == Some(values@),
            None => parse_alignments(row_view(cells@)).is_none(),
        },
    );
    before {
        let mut out = Vec::new();
        let mut index = 0;
    }
    while (index < cells.len()) invariant(
        0 <= index <= cells.len(),
        out.len() == index,
        forall|i: int| 0 <= i < index ==> alignment(cells@[i]@) == Some(out@[i]),
    ) decreases(cells.len() - index) {
        match alignment_of(cells[index].as_str()) {
            Some(a) => out.push(a),
            None => {
                canonical_proof! {
                    assert(row_view(cells@)[index as int]==cells@[index as int]@);
                    assert(!alignment(row_view(cells@)[index as int]).is_some());
                }
                return None;
            }
        }
        index += 1;
    }
    proof_loop {

    }
    proof_after {
        assert forall|i: int| 0 <= i < row_view(cells@).len() implies alignment(
            row_view(cells@)[i],
        ).is_some() by {
            assert(row_view(cells@)[i] == cells@[i]@);
            assert(alignment(cells@[i]@) == Some(out@[i]));
        }
        assert(row_view(cells@).map(|i: int, s: Seq<char>| alignment(s).unwrap()) =~= out@);
    }
    after {
        Some(out)
    }
}
