//! Reflow of generated tables whose empty rows must survive (#582).
//!
//! A source table containing a line made only of pipes is left as written,
//! because reflow would discard that line. Tables the HTML converter
//! generates still need aligning, and an empty `<tr>` becomes exactly such a
//! line, so they are reflowed without their empty rows and the empty rows are
//! put back, padded to the delimiter row's geometry.

use super::{calculate_and_format, is_pipe_only, parse_candidate, reflow_table};

/// Reflows generated table lines, keeping each pipe-only row as an empty row.
///
/// The generated lines map one to one onto output rows, so each empty row is
/// reinserted at its original position. Its geometry is the delimiter row's
/// with every non-pipe character blanked, which pads it to the column widths.
/// Without a delimiter row, or with an empty header, there is no layout to
/// copy, so the input remains unchanged.
pub(crate) fn reflow_generated_rows(lines: &[String]) -> Vec<String> {
    if !lines.iter().any(|line| is_pipe_only(line)) {
        return reflow_table(lines);
    }
    align_generated_rows(lines).unwrap_or_else(|| lines.to_vec())
}

/// A refused layout has no delimiter geometry, even when the input already
/// contains a delimiter. For example, an over-budget table stays untouched.
fn align_generated_rows(lines: &[String]) -> Option<Vec<String>> {
    if lines.iter().take(2).any(|line| is_pipe_only(line)) {
        return None;
    }
    let filled: Vec<String> = lines
        .iter()
        .filter(|line| !is_pipe_only(line))
        .cloned()
        .collect();
    let (parsed, indent) = parse_candidate(&filled)?;
    let out = calculate_and_format(&parsed, &indent, lines.len() - filled.len())?;
    if out.len() != filled.len() {
        return None;
    }
    let blank = blank_cells(out.get(1).filter(|line| is_delimiter_geometry(line))?);
    // Consume each formatted row once, without shifting the remaining rows.
    let mut formatted = out.into_iter();
    lines
        .iter()
        .map(|line| {
            if is_pipe_only(line) {
                Some(blank.clone())
            } else {
                formatted.next()
            }
        })
        .collect()
}

/// Reports whether a reflowed line is a delimiter row: pipes, dashes, colons and spaces.
fn is_delimiter_geometry(line: &str) -> bool {
    line.contains('-') && line.chars().all(|ch| matches!(ch, '|' | '-' | ':' | ' '))
}

/// Replaces every character but the pipes with a space.
fn blank_cells(line: &str) -> String {
    line.chars()
        .map(|ch| if ch == '|' { ch } else { ' ' })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Interleaved empty rows retain the admitted delimiter geometry.

    #[test]
    fn aligns_blanks_without_reordering_filled_rows() {
        let lines = ["|Wide|B|", "|---|---|", "|  |  |", "|x|y|", "|  |  |"].map(str::to_owned);
        assert_eq!(
            super::reflow_generated_rows(&lines),
            [
                "| Wide | B   |",
                "| ---- | --- |",
                "|      |     |",
                "| x    | y   |",
                "|      |     |",
            ],
            "each empty row must occupy its original slot at the full column widths"
        );
    }
}
