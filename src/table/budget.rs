//! Bound the bytes of a repaired table before producing repeated layout text.

use super::ParsedTable;

/// Maximum estimated bytes of rendered strings, excluding line terminators.
const MAX_RENDERED_BYTES: usize = 64 * 1024 * 1024;

/// Layout costs outside the parsed candidate, zero for standalone Markdown.
#[derive(Clone, Copy, Default)]
pub(crate) struct LayoutCosts {
    /// Bytes already retained for earlier HTML siblings including indentation.
    previous: usize,
    /// Indentation restored by the HTML adapter after reflow.
    indent: usize,
    /// Empty generated body rows omitted during parsing.
    pub(super) empty_rows: usize,
}

impl LayoutCosts {
    /// Reserve prior siblings before allocating the next table's padding.
    ///
    /// For example, two prior rows with two spaces each reserve four bytes
    /// in addition to the retained payload.
    pub(crate) fn for_html(payload: usize, rows: usize, indent: usize) -> Option<Self> {
        Some(Self {
            previous: payload.checked_add(rows.checked_mul(indent)?)?,
            indent,
            empty_rows: 0,
        })
    }
}

/// Charge each row the widest layout and each payload twice for pipe escaping.
///
/// Column widths already include the separator minimum. Charging their full
/// sum for padding overestimates non-empty cells but avoids rendering any row
/// just to measure it. For example, a width of ten costs at most ten spaces.
pub(super) fn admits(
    parsed: &ParsedTable,
    widths: &[usize],
    indent: &str,
    costs: LayoutCosts,
) -> bool {
    let Some(rows) = parsed
        .output_rows
        .len()
        .checked_add(usize::from(parsed.sep_cells.is_some()))
        .and_then(|rows| rows.checked_add(costs.empty_rows))
    else {
        return false;
    };
    // Two outer borders ("| " and " |") and at most one " | " per column.
    let Some(prefix) = indent.len().checked_add(costs.indent) else {
        return false;
    };
    let layout = widths
        .iter()
        .try_fold(prefix, |sum, width| sum.checked_add(*width)?.checked_add(3))
        .and_then(|bytes| bytes.checked_add(4));
    let payload = parsed
        .output_rows
        .iter()
        .flatten()
        .try_fold(costs.previous, |sum, cell| {
            sum.checked_add(cell.len().checked_mul(2)?)
        });
    layout.is_some_and(|per_row| fits(payload, per_row, rows))
}

/// Check both multiplication and addition before comparing with the limit.
///
/// A missing payload size indicates an earlier overflow and always fails.
pub(crate) fn fits(payload: Option<usize>, per_row: usize, rows: usize) -> bool {
    payload
        .and_then(|bytes| bytes.checked_add(per_row.checked_mul(rows)?))
        .is_some_and(|total| total <= MAX_RENDERED_BYTES)
}

#[cfg(test)]
mod tests {
    //! Budget limits and structural independence.

    use rstest::rstest;

    use super::{MAX_RENDERED_BYTES, fits};
    use crate::table::{is_valid_table, reflow_table};

    #[rstest]
    #[case(Some(0), MAX_RENDERED_BYTES, 1, true)]
    #[case(Some(1), MAX_RENDERED_BYTES, 1, false)]
    #[case(Some(1), usize::MAX, 1, false)]
    #[case(Some(0), usize::MAX, 2, false)]
    #[case(None, 0, 0, false)]
    fn checks_total_size(
        #[case] payload: Option<usize>,
        #[case] per_row: usize,
        #[case] rows: usize,
        #[case] expected: bool,
    ) {
        assert_eq!(
            fits(payload, per_row, rows),
            expected,
            "incorrect admission for {rows} rows of {per_row} bytes"
        );
    }

    #[rstest]
    #[case(8192, 8192, false)]
    #[case(8192, 2, true)]
    #[case(8, 8192, true)]
    fn separates_structure_from_layout(
        #[case] width: usize,
        #[case] count: usize,
        #[case] aligns: bool,
    ) {
        let mut lines = vec![format!("|{}|B|", "a".repeat(width)), "|---|---|".to_owned()];
        lines.extend(std::iter::repeat_n("|x|y|".to_owned(), count));
        assert!(
            is_valid_table(&lines),
            "a rectangular table must remain structurally valid"
        );
        let output = reflow_table(&lines);
        if aligns {
            let expected = format!("| x{} | y   |", " ".repeat(width - 1));
            assert_eq!(
                output.last(),
                Some(&expected),
                "ordinary reflow must align the last row"
            );
        } else {
            assert_eq!(output, lines, "over-budget reflow must preserve the input");
        }
    }

    #[rstest]
    #[case::empty_rows_alone(0, 8192)]
    #[case::estimate_exceeds_limit_before_actual_size(0, 8176)]
    #[case::filled_rows_already_over_limit(8192, 1)]
    fn generated_empty_rows_count_towards_the_limit(#[case] filled: usize, #[case] empty: usize) {
        let mut lines = vec![format!("|{}|B|", "a".repeat(8192)), "|---|---|".to_owned()];
        lines.extend(std::iter::repeat_n("|x|y|".to_owned(), filled));
        lines.extend(std::iter::repeat_n("|  |  |".to_owned(), empty));
        assert!(
            crate::table::reflow_generated_rows(&lines, super::LayoutCosts::default()).is_none(),
            "refusal must reach the HTML adapter for {filled} filled and {empty} empty body rows"
        );
    }
}
