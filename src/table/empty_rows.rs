//! Reflow of generated tables whose empty rows must survive (#582).
//!
//! A source table containing a line made only of pipes is left as written,
//! because reflow would discard that line. Tables the HTML converter
//! generates still need aligning, and an empty `<tr>` becomes exactly such a
//! line, so they are reflowed without their empty rows and the empty rows are
//! put back, padded to the delimiter row's geometry.

use super::{budget::LayoutCosts, calculate_and_format, is_pipe_only, parse_candidate};

/// Reflows generated table lines, keeping each pipe-only row as an empty row.
///
/// The generated lines map one to one onto output rows, so each empty row is
/// reinserted at its original position. Its geometry is the delimiter row's
/// with every non-pipe character blanked, which pads it to the column widths.
/// Without a delimiter row, or with an empty header, there is no layout to
/// copy, so the input remains unchanged.
/// Budget refusal returns `None` so the caller can retain the original HTML.
pub(crate) fn reflow_generated_rows(
    lines: &[String],
    mut costs: LayoutCosts,
) -> Option<Vec<String>> {
    if !lines.iter().any(|line| is_pipe_only(line)) {
        let Some((parsed, indent)) = parse_candidate(lines) else {
            return Some(lines.to_vec());
        };
        return calculate_and_format(&parsed, &indent, costs);
    }
    if lines.iter().take(2).any(|line| is_pipe_only(line)) {
        return Some(lines.to_vec());
    }
    let filled: Vec<String> = lines
        .iter()
        .filter(|line| !is_pipe_only(line))
        .cloned()
        .collect();
    let Some((parsed, indent)) = parse_candidate(&filled) else {
        return Some(lines.to_vec());
    };
    costs.empty_rows = lines.len() - filled.len();
    let out = calculate_and_format(&parsed, &indent, costs)?;
    if out.len() != filled.len() {
        return Some(lines.to_vec());
    }
    Some(merge_empty_rows(lines, out).unwrap_or_else(|| lines.to_vec()))
}

/// Each generated row consumes either one blank or one aligned row in order.
fn merge_empty_rows(lines: &[String], out: Vec<String>) -> Option<Vec<String>> {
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
    fn sibling_charges_apply_before_padding() {
        let lines = ["|Wide|B|", "|---|---|", "|x|y|"].map(str::to_owned);
        let costs = super::LayoutCosts::for_html(64 * 1024 * 1024 - 64, 4, 4)
            .expect("the preceding sibling fits");
        assert!(
            super::reflow_generated_rows(&lines, costs).is_none(),
            "a small table cannot reuse bytes reserved by an earlier sibling"
        );
    }

    #[test]
    fn aligns_blanks_without_reordering_filled_rows() {
        let lines = ["|Wide|B|", "|---|---|", "|  |  |", "|x|y|", "|  |  |"].map(str::to_owned);
        assert_eq!(
            super::reflow_generated_rows(&lines, super::LayoutCosts::default())
                .expect("small alternating rows should fit"),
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
