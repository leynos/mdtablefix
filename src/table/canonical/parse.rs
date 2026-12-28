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
//!
//! Embedded carriage returns and line feeds are rejected at the public
//! parser boundary. Repair uses the row scanner before sanitizing raw cells.

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use super::{model::*, text_spec::*};
#[cfg(verus_keep_ghost)]
verus! { broadcast use vstd::seq_lib::group_seq_properties; }
use super::{Table, text::trim_spaces};

#[path = "parse/alignment.rs"]
mod alignment;

pub(super) use alignment::alignments_of;

#[path = "parse/predicates.rs"]
mod predicates;

use predicates::{has_trailing_border, is_pipe_escape};

verified_loop_function! {
    /// Rejects physical line breaks in canonical source lines.
    ///
    /// `line_ok("a\nb")` is false. Every earlier character is known to satisfy the line
    /// boundary contract.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop index is below the collected character count")]
    fn line_ok(text: &str) -> bool;
    ensures(out =>
        out == (forall|i: int| 0 <= i < text@.len() ==> text@[i] != '\n' && text@[i] != '\r'),
    );
    before {
        let mut index = 0;
        let chars: Vec<char> = text.chars().collect();
        let len = chars.len();
    }
    while (index < len) invariant(
        0 <= index <= len,
        len == text@.len(),
        chars@ == text@,
        forall|i: int| 0 <= i < index ==> text@[i] != '\n' && text@[i] != '\r',
    ) decreases(len - index) {
        let c = chars[index];
        if c == '\n' || c == '\r' {
            return false;
        }
        index += 1;
    }
    after {
        true
    }
}

verified_loop_function! {
    /// Validates canonical source boundaries before structural parsing.
    ///
    /// Lines `"a"` and `"b"` are accepted. Any line containing a carriage return or line feed
    /// is rejected before parsing.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the loop bounds each line read by the input length")]
    fn input_lines_ok(lines: &[String]) -> bool;
    ensures(out =>
        out == lines_ok(strings_view(lines@)),
    );
    before {
        let mut index = 0;
    }
    while (index < lines.len()) invariant(
        0 <= index <= lines.len(),
        forall|r: int|
            #![trigger lines@[r]]
            0 <= r < index ==> forall|i: int|
                #![trigger lines@[r]@[i]]
                0 <= i < lines@[r]@.len() ==> lines@[r]@[i] != '\n' && lines@[r]@[i] != '\r',
    ) decreases(lines.len() - index) {
        if !line_ok(lines[index].as_str()) {
            canonical_proof! {assert(strings_view(lines@)[index as int]==lines@[index as int]@);}
            return false;
        }
        index += 1;
    }
    proof_after {
        assert forall|r: int|
            #![trigger strings_view(lines@)[r]]
            0 <= r < strings_view(lines@).len() implies forall|i: int|
            #![trigger strings_view(lines@)[r][i]]
            0 <= i < strings_view(lines@)[r].len() ==> strings_view(lines@)[r][i] != '\n'
                && strings_view(lines@)[r][i] != '\r' by {
            assert(strings_view(lines@)[r] == lines@[r]@);
        }
    }
    after {
        true
    }
}

verified_loop_function! {
    /// Splits on unescaped pipes, removing only the renderer's layout spaces.
    ///
    /// The interior `"a \\| b | c"` yields two cells, with `"a | b"` first. The escape guard
    /// runs before the boundary guard.
    #[expect(clippy::indexing_slicing, reason = "Verus proves the scan stays below end, bounded by the line length")]
    fn split_cells(line: &[char], start: usize, end: usize) -> Vec<String>;
    requires(
        start <= end <= line@.len(),
    );
    ensures(out =>
        strings_view(out@) == split(line@.subrange(start as int, end as int), Seq::<char>::empty()),
    );
    before {
        let mut index = start;
        let mut current = String::new();
        let mut out = Vec::new();
    }
    ghost_before {
        proof {
            reveal_strlit("");
            assert(strings_view(out@) == Seq::<Seq<char>>::empty());
            assert(current@ == Seq::<char>::empty());
            assert(strings_view(out@) + split(line@.subrange(index as int, end as int), current@)
                =~= split(line@.subrange(start as int, end as int), Seq::<char>::empty()));
            assert(line@.subrange(start as int, end as int) == line@.subrange(
                index as int,
                end as int,
            ));
        }
    }
    while (index < end) invariant(
        start <= index <= end <= line@.len(),
        strings_view(out@) + split(line@.subrange(index as int, end as int), current@) == split(
            line@.subrange(start as int, end as int),
            Seq::<char>::empty(),
        ),
    ) decreases(end - index) {
        if is_pipe_escape(line, index, end) {
            current.push('|');
            index += 2;
        } else if line[index] == '|' {
            out.push(trim_spaces(current.as_str()));
            current.clear();
            index += 1;
        } else {
            current.push(line[index]);
            index += 1;
        }
    }
    ghost_loop {
        let ghost previous_index = index;
        let ghost previous_current = current@;
        let ghost previous_cells = out@;
    }
    proof_loop {
        reveal_strlit("");
        reveal_strlit("|");
        let before = line@.subrange(previous_index as int, end as int);
        if index == previous_index + 2 {
            assert(before[0] == '\\' && before[1] == '|');
            assert(current@ =~= previous_current.push('|'));
            assert(before.skip(2) =~= line@.subrange(index as int, end as int));
            assert(split(before, previous_current) == split(
                line@.subrange(index as int, end as int),
                current@,
            ));
        } else {
            assert(before.drop_first() =~= line@.subrange(index as int, end as int));
        }
        if previous_cells.len() < out.len() {
            assert(before[0] == '|');
            assert(current@ == Seq::<char>::empty());
            assert(strings_view(out@) =~= strings_view(previous_cells).push(trim(previous_current)));
            assert(split(before, previous_current) == seq![trim(previous_current)] + split(
                line@.subrange(index as int, end as int),
                current@,
            ));
        } else if index == previous_index + 1 {
            assert(current@ =~= previous_current.push(before[0]));
            assert(!(before.len() > 1 && before[0] == '\\' && before[1] == '|') && before[0] != '|');
            assert(split(before, previous_current) == split(
                line@.subrange(index as int, end as int),
                current@,
            ));
        }
    }
    proof_after {
        assert(line@.subrange(index as int, end as int) == Seq::<char>::empty());
    }
    after {
        out.push(trim_spaces(current.as_str()));
        out
    }
}

verified_kernel_function! {
    /// Removes optional border pipes and splits the interior.
    ///
    /// `parse_row("| a | b |")` yields `["a", "b"]`. Only an unescaped trailing pipe is removed
    /// as a border.
    pub(super) fn parse_row(line: &str) -> Vec<String>;
    ensures(out =>
        strings_view(out@) == super::model::parse_row(line@),
    );
    {
        let trimmed = trim_spaces(line);
        let chars: Vec<char> = trimmed.as_str().chars().collect();
        let len = chars.len();
        let start = match chars.first() { Some('|') => 1, _ => 0 };
        let end = if has_trailing_border(&chars, start)
        {
            len - 1
        } else {
            len
        };
        split_cells(&chars, start, end)
    }
}

verified_loop_function! {
    /// Parses a header, delimiter row, and body into a normalized table.
    ///
    /// Border pipes and ASCII layout spaces are accepted and removed. The second
    /// line must contain the alignment delimiters, and every content row must
    /// contain that many cells. Embedded carriage returns or line feeds are
    /// rejected. Malformed row recovery belongs to [`super::canonical_repair`].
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
    /// assert_eq!(
    ///     table.align,
    ///     vec![Align::None, Align::None],
    ///     "delimiter alignments must survive"
    /// );
    /// assert_eq!(
    ///     table.rows[1],
    ///     vec!["1".to_string(), "x".to_string()],
    ///     "layout spaces must be removed"
    /// );
    /// ```
    ///
    /// On unframed input the immediately preceding backslash escapes a
    /// final pipe even after another backslash. For example, `a\\|` yields
    /// `a\|`. Production `split_cells` treats an even backslash count as a
    /// border here. Rendered rows always separate the border with a space.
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
    /// assert!(
    ///     canonical_parse(&lines).is_none(),
    ///     "ragged rows must be rejected"
    /// );
    /// ```
    #[expect(clippy::indexing_slicing, reason = "Verus proves the two-line minimum and loop guard bound all line reads")]
    pub fn canonical_parse(lines: &[String]) -> Option<Table>;
    ensures(out =>
        match out {
            Some(t) => parse(strings_view(lines@)) == Some(t@),
            None => parse(strings_view(lines@)).is_none(),
        },
    );
    before {
        if lines.len() < 2 || !input_lines_ok(lines) {
            return None;
        }
        let header = parse_row(lines[0].as_str());
        let alignment_cells = parse_row(lines[1].as_str());
        let align = alignments_of(&alignment_cells)?;
        if header.len() != align.len() {
            canonical_proof! { assert(parsed_rows(strings_view(lines@))[0]==super::model::parse_row(lines@[0]@)); }
            return None;
        }
        let mut rows = Vec::new();
        rows.push(header);
        let mut index = 2;
    }
    while (index < lines.len()) invariant(
        2 <= index <= lines.len(),
        rows.len() == index - 1,
        lines_ok(strings_view(lines@)),
        parse_alignments(super::model::parse_row(lines@[1]@)) == Some(align@),
        forall|r: int|
            0 <= r < rows@.len() ==> row_view(rows@[r]@) == parsed_rows(strings_view(lines@))[r],
        forall|r: int| 0 <= r < rows@.len() ==> rows@[r]@.len() == align.len(),
    ) decreases(lines.len() - index) {
        let cells = parse_row(lines[index].as_str());
        if cells.len() != align.len() {
            canonical_proof! {
                assert(parsed_rows(strings_view(lines@))[index as int-1]==super::model::parse_row(lines@[index as int]@));
            }
            return None;
        }
        rows.push(cells);
        index += 1;
    }
    proof_loop {
        assert(parsed_rows(strings_view(lines@))[index as int - 2] == super::model::parse_row(
            lines@[index as int - 1]@,
        ));
    }
    proof_after {
        assert(rows_view(rows@) =~= parsed_rows(strings_view(lines@)));
        assert forall|r: int| 0 <= r < parsed_rows(strings_view(lines@)).len() implies parsed_rows(
            strings_view(lines@),
        )[r].len() == align.len() by {
            assert(parsed_rows(strings_view(lines@))[r] == row_view(rows@[r]@));
        }
    }
    after {
        Some(Table { rows, align })
    }
}
