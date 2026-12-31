//! Buffer one contiguous HTML table candidate until its outermost close.
//!
//! [`HtmlTableState`] keeps the inactive `Outside` case separate from
//! `Inside { buf, depth }`, where buffered source lines and positive
//! [`NonZeroUsize`] nesting depth travel together. The parent module's
//! [`super::convert_html_tables`] helper feeds lines to this state and converts a
//! completed block through [`table_lines_to_markdown`]. It counts tags per
//! line with [`TABLE_TAG_RE`] and [`TABLE_END_RE`]. A line that opens and closes
//! the outermost table is buffered and converted immediately by
//! `push_html_line`. The state does not order opening and closing tags on that
//! line. `flush_raw` returns an unfinished block verbatim at end of input;
//! [`super::convert_html_tables`] also calls it at a fence boundary. The simpler
//! `html_table_to_markdown` helper flushes only at end of input and does not
//! track Markdown fences. Debug events report depth updates, conversions, and
//! raw flushes.

use std::num::NonZeroUsize;

use tracing::debug;

use super::{TABLE_END_RE, TABLE_TAG_RE, table_lines_to_markdown};

/// Buffers a contiguous HTML table block while tracking nested table depth.
#[derive(Default)]
pub(super) enum HtmlTableState {
    /// No HTML table block is being buffered.
    #[default]
    Outside,
    /// Buffers one candidate block until its outermost table closes.
    Inside {
        /// Original lines retained until the outermost table closes or conversion is abandoned.
        buf: Vec<String>,
        /// Positive number of open table elements in the buffered block.
        depth: NonZeroUsize,
    },
}

impl HtmlTableState {
    /// Flushes buffered source lines unchanged when the block cannot be converted safely.
    pub(super) fn flush_raw(&mut self, out: &mut Vec<String>) {
        if let Self::Inside { buf, depth } = std::mem::take(self) {
            debug!(
                line_count = buf.len(),
                depth = depth.get(),
                "flushing buffered HTML table block without conversion"
            );
            out.extend(buf);
        }
    }

    /// Adds one source line, converting the block when the outermost table closes.
    pub(super) fn push_html_line(&mut self, line: &str, out: &mut Vec<String>) {
        let trimmed = line.trim_start();
        let start_count = TABLE_TAG_RE.find_iter(trimmed).count();
        let end_count = TABLE_END_RE.find_iter(trimmed).count();
        let previous = std::mem::take(self);
        let (mut buf, previous_depth) = match previous {
            Self::Outside => (Vec::new(), 0),
            Self::Inside { buf, depth } => (buf, depth.get()),
        };
        buf.push(line.to_owned());
        let depth = previous_depth
            .saturating_add(start_count)
            .saturating_sub(end_count);
        debug!(
            previous_depth,
            start_count,
            end_count,
            depth,
            buffered_lines = buf.len(),
            "updated HTML table buffer depth"
        );
        if let Some(depth) = NonZeroUsize::new(depth) {
            *self = Self::Inside { buf, depth };
        } else {
            debug!(
                line_count = buf.len(),
                "converting HTML table block to Markdown"
            );
            out.extend(table_lines_to_markdown(&buf));
        }
    }
}
