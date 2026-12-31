//! Admission checks for a single buffered HTML block, including sibling tables.

use markup5ever_rcdom::{Handle, NodeData};

/// Maximum joined source bytes before parsing a single block.
const MAX_SOURCE_BYTES: usize = 8 * 1024 * 1024;
/// Total visit allowance shared by every sibling in the parsed document.
const MAX_NODES: usize = 262_144;
/// Maximum nesting levels, counting the document root as level one.
const MAX_DEPTH: usize = 128;

/// Joined byte count for one candidate. Refusal persists until the block ends.
#[derive(Debug)]
pub(super) struct SourceBudget(Option<usize>);

impl Default for SourceBudget {
    fn default() -> Self { Self(Some(0)) }
}

impl SourceBudget {
    /// Charge the separator before copying a continuation line.
    ///
    /// For example, two empty lines cost one byte.
    pub(super) fn admit(&mut self, length: usize, needs_separator: bool) -> bool {
        self.0 = self
            .0
            .and_then(|bytes| bytes.checked_add(usize::from(needs_separator)))
            .and_then(|bytes| bytes.checked_add(length))
            .filter(|&bytes| bytes <= MAX_SOURCE_BYTES);
        self.0.is_some()
    }
}

/// Bound the generated Markdown passed to the row parser, before splitting.
///
/// For example, escaped pipes may make generated text larger than its HTML.
pub(super) fn admits_generated(rows: &[String]) -> bool {
    let mut budget = SourceBudget::default();
    rows.iter()
        .enumerate()
        .all(|(index, row)| budget.admit(row.len(), index != 0))
}

/// Bound all subsequent recursive walks before collecting any row handles.
///
/// For example, sibling tables share the node allowance but each starts at
/// the same depth. Rejecting before descent also bounds this check's stack.
pub(super) fn admits_dom(root: &Handle) -> bool {
    let mut remaining = MAX_NODES;
    visit(root, MAX_DEPTH, &mut remaining)
}

/// Each admitted node consumes one visit and its children have one less level.
fn visit(node: &Handle, levels: usize, remaining: &mut usize) -> bool {
    if levels == 0 || *remaining == 0 {
        return false;
    }
    *remaining -= 1;
    // RcDom attaches the template document fragment outside ordinary children.
    if let NodeData::Element {
        template_contents, ..
    } = &node.data
        && template_contents
            .borrow()
            .as_ref()
            .is_some_and(|fragment| !visit(fragment, levels - 1, remaining))
    {
        return false;
    }
    node.children
        .borrow()
        .iter()
        .all(|child| visit(child, levels - 1, remaining))
}

/// Charge rendered lines and repeated indentation before creating indented rows.
///
/// For example, three rows with a four-byte indent cost twelve extra bytes.
pub(super) fn admit_rows(
    previous_bytes: usize,
    previous_rows: usize,
    lines: &[String],
    indent: &str,
) -> Option<usize> {
    let payload = lines
        .iter()
        .try_fold(previous_bytes, |sum, line| sum.checked_add(line.len()))?;
    let rows = previous_rows.checked_add(lines.len())?;
    crate::table::budget::fits(Some(payload), indent.len(), rows).then_some(payload)
}

#[cfg(test)]
mod tests {
    //! Exact work limits, independent of the number of implied HTML elements.

    use html5ever::{driver::ParseOpts, parse_document, tendril::TendrilSink};
    use markup5ever_rcdom::RcDom;

    use super::{MAX_SOURCE_BYTES, SourceBudget, admit_rows, visit};

    #[test]
    fn source_budget_includes_inserted_newlines() {
        let mut budget = SourceBudget::default();
        assert!(
            budget.admit(MAX_SOURCE_BYTES, false),
            "the exact byte limit should fit"
        );
        assert!(!budget.admit(0, true), "one more newline exceeds the limit");
    }

    #[test]
    fn sibling_tables_share_payload_and_indent_budget() {
        let rows = ["row".to_owned()];
        let limit = 64 * 1024 * 1024;
        assert_eq!(
            admit_rows(limit - 5, 1, &rows, " "),
            Some(limit - 2),
            "both indent bytes should fit at the exact limit"
        );
        assert_eq!(
            admit_rows(limit - 4, 1, &rows, " "),
            None,
            "a previous sibling's indentation must count"
        );
    }

    #[test]
    fn visits_stop_at_the_shared_node_limit() {
        let dom =
            parse_document(RcDom::default(), ParseOpts::default()).one("<p>one</p><p>two</p>");
        let mut available = 100;
        assert!(visit(&dom.document, 128, &mut available), "small DOM fits");
        let mut short = 100 - available - 1;
        assert!(
            !visit(&dom.document, 128, &mut short),
            "sibling branches must share the same allowance"
        );
        assert_eq!(short, 0, "walk must stop when the last visit is spent");
    }
}
