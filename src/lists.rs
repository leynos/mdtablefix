//! Ordered list renumbering utilities.

mod containment;

use containment::{Level, classified_block, prefix_width, retained};
use regex::Regex;
use tracing::debug;

use crate::{
    classify::{ClassifyCtx, LineClass, classify_line_with_body, list_content_indent},
    list_interrupt::interrupts_paragraph,
    wrap::{FenceObservation, FenceTracker},
};

/// Splits a numbered list item into indentation, separator, and content slices.
///
/// The returned indentation width treats a tab as four columns so nested counters use the same
/// depth model as the Markdown block parser.
fn parse_numbered(line: &str) -> Option<(usize, &str, &str, &str)> {
    static NUMBERED_RE: std::sync::LazyLock<Regex> = lazy_regex!(
        r"^(\s*)(?:[1-9][0-9]*)\.(\s+)(.*)",
        "numbered list item pattern should compile",
    );
    let cap = NUMBERED_RE.captures(line)?;
    let indent_str = cap.get(1)?.as_str();
    let indent = indent_len(indent_str);
    let sep = cap.get(2)?.as_str();
    let rest = cap.get(3)?.as_str();
    Some((indent, indent_str, sep, rest))
}

/// Rebuilds a line with `strip` columns of its indentation removed.
///
/// Classifying a line relative to the item that contains it lets a block
/// indented four or more columns in absolute terms read as the heading or
/// break it is inside that item, rather than as indented code.
fn relative_to(line: &str, indent: usize, strip: usize) -> String {
    format!(
        "{}{}",
        " ".repeat(indent.saturating_sub(strip)),
        line.trim_start()
    )
}
/// Reports whether a line's text can be continued by a following line, as paragraph text can.
///
/// The line is classified without its indentation: inside a list item,
/// paragraph text is often indented four or more columns, which the
/// context-free classifier would otherwise read as indented code. A bullet
/// item's first line is its paragraph's first line too.
fn holds_paragraph_text(line: &str) -> bool {
    matches!(
        classify_line_with_body(line.trim_start(), &ClassifyCtx::default()).class,
        LineClass::ParagraphText | LineClass::ListItem
    )
}

/// Returns whether a fenced or blank line passes through untouched, and if so whether it is blank.
///
/// Fence markers, fenced content and blank lines are copied as written; the
/// caller only needs to know whether the line counts as a blank line.
fn passes_through(fence: FenceObservation, line: &str) -> Option<bool> {
    let is_blank = line.trim().is_empty();
    (fence.is_fence_marker || fence.is_in_fence || is_blank).then_some(is_blank)
}

/// Reports whether a numbered line directly below paragraph text continues that paragraph.
///
/// It does when its marker is not `1.` and no active list at its column
/// continues: only a list starting at 1 can interrupt a paragraph.
fn continues_paragraph(state: &ListState, line: &str) -> bool {
    parse_numbered(line).is_some_and(|(indent, ..)| {
        let starts_at_one = line.trim_start().split('.').next() == Some("1");
        !starts_at_one && !state.has_list_at(indent)
    })
}

/// Measures indentation in parser columns, expanding tabs to four columns.
fn indent_len(indent: &str) -> usize { prefix_width(indent.as_bytes()) }

/// Measures a line's leading whitespace in parser columns.
fn leading_indent(line: &str) -> usize {
    let indent_end = line
        .char_indices()
        .find(|&(_, c)| !c.is_whitespace())
        .map_or(line.len(), |(i, _)| i);
    indent_len(&line[..indent_end])
}

/// Ordered levels own their counters and content columns together.
#[derive(Default)]
struct ListState {
    /// Active levels from outermost to innermost.
    levels: Vec<Level>,
}

impl ListState {
    /// Remove levels deeper than the returning marker.
    fn prune_deeper(&mut self, indent: usize) {
        while self.levels.last().is_some_and(|level| level.depth > indent) {
            self.levels.pop();
        }
    }

    /// Check for a marker at this exact depth.
    fn has_list_at(&self, indent: usize) -> bool {
        self.levels.iter().any(|level| level.depth == indent)
    }

    /// Resume the surviving level or start a fresh sequence at one.
    fn next_number(&mut self, indent: usize, sep: &str, rest: &str) -> usize {
        self.prune_deeper(indent);
        let current = containment::number_item(&mut self.levels, indent, sep.as_bytes());
        // Preserve the legacy classifier's handling of Unicode whitespace
        // accepted by the regex outside the Markdown separator alphabet.
        if !sep.bytes().all(|byte| matches!(byte, b' ' | b'\t')) {
            let body = format!("{current}.{sep}{rest}");
            self.record_content_column(list_content_indent(&body, indent));
        }
        current
    }

    /// Return the deepest column containing the block within the surviving prefix.
    fn containing_content_column(&self, indent: usize) -> usize {
        self.levels
            .iter()
            .take(retained(&self.levels, indent))
            .map(|level| level.content)
            .max()
            .unwrap_or(0)
    }

    /// Record the content column after the current item has been numbered.
    fn record_content_column(&mut self, column: usize) {
        if let Some(level) = self.levels.last_mut() {
            level.content = column;
        }
    }

    /// Discard the first level that cannot contain the block and its descendants.
    fn end_lists_at(&mut self, column: usize) {
        debug!(
            column,
            indent_depths = self.levels.len(),
            "ending ordered lists whose items cannot contain the block"
        );
        let _ = containment::end_lists_at(&mut self.levels, column);
    }

    /// Applies a non-item block at `indent` to the active lists.
    ///
    /// After a blank line, any block left of an item's content column ends
    /// that item's list: a paragraph, a table, a block quote, an HTML block or
    /// a bullet list alike. A block that can interrupt a paragraph does so
    /// without the blank line. Otherwise the line continues the enclosing item
    /// lazily, and only deeper lists end.
    fn apply_block(&mut self, indent: usize, line: &str, prev_blank: bool) {
        if prev_blank || interrupts_paragraph(line) {
            self.end_lists_at(indent);
        } else {
            self.prune_deeper(indent);
        }
    }
}

/// Renumber ordered Markdown list items across the given lines.
/// Renumber ordered Markdown list items across the given lines.
/// - Preserve code fences; do not renumber inside them. A fence line left of a list's content
///   column ends that list.
/// - End the lists at or right of a heading's or thematic break's column; one indented into an item
///   leaves that item's list counting, and one at column 0 ends every list.
/// - End a list at any other block left of its content column that follows a blank line, and at a
///   block that can interrupt a paragraph (a bullet item with content, a block quote, an HTML
///   block) with or without one; the next list restarts at one.
#[must_use]
pub fn renumber_lists(lines: &[String]) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    let mut state = ListState::default();
    // Track fenced code blocks consistently across list processing.
    let mut fences = FenceTracker::default();
    let mut prev_blank = lines.first().is_none_or(|l| l.trim().is_empty());
    // Whether the previous line is paragraph text a numbered line could continue.
    let mut prev_text = false;

    for line in lines {
        let fence = fences.observe_source_line(line);
        if fence.is_fence_marker {
            // A fence line left of a list's content column is a sibling block,
            // not item content, so it ends that list as a paragraph would. A
            // closing fence left of its opener is outside the item too.
            state.end_lists_at(leading_indent(line));
        }
        if let Some(is_blank) = passes_through(fence, line) {
            out.push(line.clone());
            prev_blank = is_blank;
            prev_text = false;
            continue;
        }
        if prev_text && continues_paragraph(&state, line) {
            // Only a list starting at 1 can interrupt a paragraph (issue
            // #573), so this line continues the paragraph above it.
            // Renumbering it to `1.` would turn the text into a list item.
            out.push(line.clone());
            prev_blank = false;
            continue;
        }
        if let Some((indent, indent_str, sep, rest)) = parse_numbered(line) {
            let current = state.next_number(indent, sep, rest);
            out.push(format!("{indent_str}{current}.{sep}{rest}"));
            prev_blank = false;
            prev_text = true;
            continue;
        }
        let indent = leading_indent(line);
        let relative = relative_to(line, indent, state.containing_content_column(indent));
        let classified = classify_line_with_body(&relative, &ClassifyCtx::default());
        let prefix = &relative[..relative.len() - classified.body.len()];
        if let Some(column) = classified_block(classified.class, prefix.contains('>'), indent) {
            state.end_lists_at(column);
            out.push(line.clone());
            prev_blank = false;
            prev_text = false;
            continue;
        }
        state.apply_block(indent, line, prev_blank);
        out.push(line.clone());
        prev_blank = false;
        prev_text = holds_paragraph_text(line);
    }
    out
}

#[cfg(test)]
#[path = "lists_tests.rs"]
mod tests;
