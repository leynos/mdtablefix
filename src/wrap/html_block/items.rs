//! Resolve HTML indentation against the list items containing a line.

use super::{BULLET_RE, BlockquotePrefix, structural_content_indent};
use crate::classify::list_content_indent;

/// Keep only ancestor columns that still contain the current non-blank line.
#[derive(Default)]
pub(super) struct Items {
    /// Content columns increase from the outermost to the innermost item.
    columns: Vec<usize>,
    /// Moving between blockquotes starts a new list context.
    depth: usize,
    /// Required indentation before each quote nested inside a list.
    ancestors: Vec<(usize, usize)>,
}

impl Items {
    /// Return the item-relative line, quote depth, containment column and marker presence.
    pub(super) fn observe<'a>(
        &mut self,
        line: &'a str,
        depth: usize,
    ) -> (&'a str, usize, usize, bool) {
        self.ancestors.clear();
        if self.depth != depth {
            self.columns.clear();
            self.depth = depth;
        }
        if line.trim().is_empty() {
            return (line, depth, 0, false);
        }
        let indent = structural_content_indent(line, line);
        while self.columns.last().is_some_and(|&column| column > indent) {
            self.columns.pop();
        }
        let parent = self.columns.last().copied().unwrap_or_default();
        if indent.saturating_sub(parent) > 3 {
            return (line, depth, parent, false);
        }
        let body = line.trim_start_matches([' ', '\t']);
        self.strip_markers(body, indent, parent)
    }

    /// Check the original line before the wrapper strips quote indentation.
    /// For example, a top-level quote cannot continue a quote inside a list.
    pub(super) fn contains_quotes(&self, line: &str) -> bool {
        let mut segments = line.split('>');
        let mut seen = 0;
        for &(depth, required) in &self.ancestors {
            let Some(segment) = segments.nth(depth - seen) else {
                return false;
            };
            let indent = if depth == 0 {
                segment
            } else {
                segment.strip_prefix(' ').unwrap_or(segment)
            };
            if structural_content_indent(indent, indent) < required {
                return false;
            }
            seen = depth + 1;
        }
        true
    }

    /// Each additional marker establishes one nested content column.
    fn strip_markers<'a>(
        &mut self,
        mut body: &'a str,
        indent: usize,
        parent: usize,
    ) -> (&'a str, usize, usize, bool) {
        let mut column = indent;
        let mut marker = false;
        while let Some(prefix) = BULLET_RE.captures(body).and_then(|caps| caps.get(1)) {
            marker = true;
            column = list_content_indent(body, column);
            self.columns.push(column);
            body = body.get(prefix.end()..).unwrap_or_default();
            // The wrapper has already removed leading quotes. A list can
            // introduce another quote, whose content starts a fresh item stack.
            if let Some(quote) = BlockquotePrefix::parse(body) {
                self.ancestors.push((self.depth, column));
                self.depth += quote.depth();
                self.columns.clear();
                column = 0;
                body = quote.inner();
            }
        }
        (
            body,
            self.depth,
            if marker { column } else { parent },
            marker,
        )
    }
}
