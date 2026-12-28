//! Pre-order discovery of outer tables and their owned rows after DOM admission.

use markup5ever_rcdom::Handle;

use super::is_element;

/// Collect matches in document order, pruning before entering owned subtrees.
///
/// For example, table discovery stops at each outer table. Row discovery
/// starts inside that table and stops at each row or nested table.
pub(super) fn collect_matching(
    handle: &Handle,
    pred: impl Fn(&Handle) -> bool + Copy,
    descend: fn(&Handle) -> bool,
    out: &mut Vec<Handle>,
) {
    if pred(handle) {
        out.push(handle.clone());
    }
    if descend(handle) {
        for child in handle.children.borrow().iter() {
            collect_matching(child, pred, descend, out);
        }
    }
}

/// Collect outer tables only. Nested tables contribute their text to a cell.
pub(super) fn collect_tables(handle: &Handle, tables: &mut Vec<Handle>) {
    collect_matching(
        handle,
        |node| is_element(node, "table"),
        |node| !is_element(node, "table"),
        tables,
    );
}

/// Walk through row groups such as tbody, stopping at ownership boundaries.
pub(super) fn collect_rows(handle: &Handle, rows: &mut Vec<Handle>) {
    for child in handle.children.borrow().iter() {
        collect_matching(
            child,
            |node| is_element(node, "tr"),
            |node| !is_element(node, "tr") && !is_element(node, "table"),
            rows,
        );
    }
}
