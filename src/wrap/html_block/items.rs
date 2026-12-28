//! Resolve HTML indentation against the list items containing a line.

use super::{BULLET_RE, leading_indent};

/// Keep only ancestor columns that still contain the current non-blank line.
#[derive(Default)]
pub(super) struct Items {
    /// Content columns increase from the outermost to the innermost item.
    columns: Vec<usize>,
    /// Moving between blockquotes starts a new list context.
    depth: usize,
}

impl Items {
    /// Return the item-relative line, containment column and marker presence.
    pub(super) fn observe<'a>(&mut self, line: &'a str, depth: usize) -> (&'a str, usize, bool) {
        if self.depth != depth {
            self.columns.clear();
            self.depth = depth;
        }
        if line.trim().is_empty() {
            return (line, 0, false);
        }
        let (indent, bytes) = leading_indent(line);
        while self.columns.last().is_some_and(|&column| column > indent) {
            self.columns.pop();
        }
        let parent = self.columns.last().copied().unwrap_or_default();
        if indent.saturating_sub(parent) > 3 {
            return (line, parent, false);
        }
        let body = line.get(bytes..).unwrap_or_default();
        self.strip_markers(body, indent, parent)
    }

    /// Each additional marker establishes one nested content column.
    fn strip_markers<'a>(
        &mut self,
        mut body: &'a str,
        indent: usize,
        parent: usize,
    ) -> (&'a str, usize, bool) {
        let mut column = indent;
        while let Some(prefix) = BULLET_RE.captures(body).and_then(|caps| caps.get(1)) {
            column += prefix
                .as_str()
                .chars()
                .map(|ch| if ch == '\t' { 4 } else { 1 })
                .sum::<usize>();
            self.columns.push(column);
            body = body.get(prefix.end()..).unwrap_or_default();
        }
        if column > indent {
            (body, column, true)
        } else {
            (body, parent, false)
        }
    }
}
