//! Line buffering and table-flush state machine for stream processing.
//!
//! [`ProcessBuffer`] accumulates lines while [`super::process_stream_inner`] walks
//! the input, deciding when a run of lines forms a Markdown table and should
//! be reflowed. It is kept in its own module so the orchestration in the
//! parent [`process`](super) module stays within the repository size limit.

use statelet::{StateName, fields};
use tracing::{Span, debug};

use crate::{
    classify::{ClassifyCtx, LineClass, classify_line_with_body},
    ellipsis::replace_ellipsis,
    table::reflow_table,
    wrap::{LinkReferenceMatcher, classify_block, leading_indent},
};

/// Substitutions that must precede table reflow so it measures final cell text.
pub(super) struct TableSubstitutions {
    /// Whether ellipsis replacement must run before table widths are measured.
    pub(super) ellipsis: bool,
    /// Whether code-emphasis repair must run before table widths are measured.
    pub(super) code_emphasis: bool,
}

/// Whether the pending buffer is ordinary text or a table candidate.
#[derive(Clone, Copy)]
enum BufferMode {
    /// The buffer holds no table run.
    Text,
    /// The buffer holds a table candidate awaiting validation.
    Table,
}

impl StateName for BufferMode {
    fn state_name(&self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Table => "Table",
        }
    }
}

/// Reports whether a classifier decision opens a top-level table run.
///
/// A quoted pipe body is not a top-level table row, and a delimiter is only a
/// table start when its own body leads with the pipe: the classifier accepts a
/// bare delimiter run that closes an existing table instead.
fn opens_table_run(
    line_class: LineClass,
    body: &str,
    is_quoted: bool,
    is_structural_table_line: bool,
) -> bool {
    if is_quoted {
        return false;
    }
    is_structural_table_line
        && (line_class == LineClass::TableRow
            || (line_class == LineClass::TableDelimiter && body.starts_with('|')))
}

/// The event label describing the line a fence boundary received.
const fn fence_event(is_fence_marker: bool) -> &'static str {
    if is_fence_marker {
        "fence_marker"
    } else {
        "other_line"
    }
}

/// Identifies a non-empty line whose indentation makes it an indented code
/// block rather than a table row.
fn is_indented_content_line(line: &str) -> bool {
    let (indent_width, first_content_byte) = leading_indent(line);
    indent_width >= 4
        && line[first_content_byte..]
            .chars()
            .any(|c| !c.is_whitespace())
}

// Note: `warn` is intentionally not imported. `flush` only calls
// `reflow_table` after its `buf.is_empty()` guard, and `reflow_table` returns
// an empty vector solely for empty input; for any non-empty input it yields
// either the reflowed table or the original lines verbatim. An empty result
// from a non-empty buffer is therefore unreachable, so no `warn!` is needed.

/// Flushes buffered lines to `out`, formatting as a table when required.
///
/// Fields are private; the parent module drives the buffer through the
/// narrow [`new`](Self::new), [`push_out`](Self::push_out),
/// [`handle_fence_line`](Self::handle_fence_line),
/// [`handle_table_line`](Self::handle_table_line), [`flush`](Self::flush),
/// and [`finish`](Self::finish) API so the table-detection invariants
/// stay encapsulated.
pub(super) struct ProcessBuffer {
    /// Completed output rows, including rows flushed from the pending buffer.
    out: Vec<String>,
    /// Parallel markers identifying rows that came from a valid table.
    table_lines: Vec<bool>,
    /// Lines awaiting classification as table content or ordinary output.
    buf: Vec<String>,
    /// The mode governing whether pending lines form a table candidate.
    mode: BufferMode,
    /// Whether ellipsis replacement is enabled for the next table flush.
    ellipsis: bool,
    /// Whether code-emphasis repair is enabled for the next table flush.
    code_emphasis: bool,
}

impl ProcessBuffer {
    /// Creates an empty buffer with the substitutions needed before table
    /// reflow during [`flush`](Self::flush).
    pub(super) fn new(substitutions: &TableSubstitutions) -> Self {
        Self {
            out: Vec::new(),
            table_lines: Vec::new(),
            buf: Vec::new(),
            mode: BufferMode::Text,
            ellipsis: substitutions.ellipsis,
            code_emphasis: substitutions.code_emphasis,
        }
    }

    /// Appends a finished line directly to the output, without touching the
    /// pending table buffer. Callers that must preserve table/verbatim
    /// ordering call [`flush`](Self::flush) first.
    pub(super) fn push_out(&mut self, line: String) {
        self.out.push(line);
        self.table_lines.push(false);
    }

    /// Flushes pending lines, consumes the buffer, and returns output lines
    /// with their table markers.
    ///
    /// This drains pending buffered lines internally, so callers do not need a
    /// separate [`flush`](Self::flush) call before finishing.
    pub(super) fn finish(mut self) -> (Vec<String>, Vec<bool>) {
        self.flush();
        (self.out, self.table_lines)
    }

    /// Drains any buffered lines into `out`, reflowing them as a table when
    /// the run was recognised as one.
    ///
    /// When the buffer is non-empty this upholds the invariant that `buf` is
    /// empty and `mode` is `Text` on return, so the next line starts a
    /// fresh detection window. An empty buffer short-circuits and leaves
    /// `mode` untouched: with nothing to drain there is no run to close, so
    /// flushing is a no-op that preserves ordering against
    /// [`push_out`](Self::push_out) without emitting a spurious blank flush.
    /// Ellipsis replacement is applied here, *before* [`reflow_table`], because
    /// reflow measures column widths from the final cell text; substituting
    /// afterwards would change cell widths without re-padding the table.
    ///
    /// Invalid table candidates are emitted verbatim and marked as ordinary
    /// rows, so later stages never mistake a failed candidate for a table.
    #[tracing::instrument(
        level = "trace",
        skip_all,
        fields(
            {fields::TRANSITION_NAME} = "flush",
            {fields::TRANSITION_STATE_BEFORE} = self.mode.state_name(),
            {fields::TRANSITION_EVENT} = "flush_requested",
            {fields::TRANSITION_OUTCOME} = tracing::field::Empty,
        )
    )]
    pub(super) fn flush(&mut self) {
        debug!(
            in_table = matches!(self.mode, BufferMode::Table),
            lines = self.buf.len(),
            "ProcessBuffer::flush"
        );
        if self.buf.is_empty() {
            Span::current().record(fields::TRANSITION_OUTCOME, "empty");
            return;
        }
        let buffered = std::mem::take(&mut self.buf);
        if matches!(self.mode, BufferMode::Table) {
            if !crate::table::is_valid_table(&buffered) {
                self.table_lines
                    .extend(std::iter::repeat_n(false, buffered.len()));
                self.out.extend(buffered);
                self.mode = BufferMode::Text;
                Span::current().record(fields::TRANSITION_OUTCOME, "rejected");
                return;
            }
            let table_lines = if self.code_emphasis {
                crate::code_emphasis::fix_code_emphasis(&buffered)
            } else {
                buffered
            };
            let table_lines = if self.ellipsis {
                replace_ellipsis(&table_lines)
            } else {
                table_lines
            };
            let table_lines = reflow_table(&table_lines);
            self.table_lines
                .extend(std::iter::repeat_n(true, table_lines.len()));
            self.out.extend(table_lines);
            Span::current().record(fields::TRANSITION_OUTCOME, "reflowed");
        } else {
            self.table_lines
                .extend(std::iter::repeat_n(false, buffered.len()));
            self.out.extend(buffered);
            Span::current().record(fields::TRANSITION_OUTCOME, "verbatim");
        }
        self.mode = BufferMode::Text;
    }

    /// Emits `line` verbatim after first flushing any pending table.
    ///
    /// The flush is mandatory: a verbatim line (a code fence, for instance)
    /// closes whatever table run preceded it, and appending it directly to
    /// `out` without flushing would let it jump ahead of buffered rows that
    /// belong earlier in the document. Flushing first keeps source ordering
    /// intact. Fence markers and other protected lines use this boundary to
    /// prevent content from one Markdown block entering a neighbouring table
    /// run.
    pub(super) fn push_verbatim(&mut self, line: &str) {
        self.flush();
        self.push_out(line.to_string());
    }

    /// Consumes a code-fence marker line, returning `true` when it was handled.
    ///
    /// A fence marker can never be part of a table, so it must terminate the
    /// current run; the line is emitted through
    /// [`push_verbatim`](Self::push_verbatim) so the pending table flushes
    /// first and ordering is preserved. Non-marker lines return `false`
    /// immediately, signalling the caller to fall through to its in-fence and
    /// table-detection handling; this method deliberately makes no decision
    /// about lines *inside* a fence.
    #[tracing::instrument(
        level = "trace",
        skip_all,
        fields(
            {fields::TRANSITION_NAME} = "handle_fence_line",
            {fields::TRANSITION_STATE_BEFORE} = self.mode.state_name(),
            {fields::TRANSITION_EVENT} = fence_event(is_fence_marker),
            {fields::TRANSITION_OUTCOME} = tracing::field::Empty,
        )
    )]
    pub(super) fn handle_fence_line(&mut self, line: &str, is_fence_marker: bool) -> bool {
        if !is_fence_marker {
            Span::current().record(fields::TRANSITION_OUTCOME, "declined");
            return false;
        }

        self.push_verbatim(line);
        Span::current().record(fields::TRANSITION_OUTCOME, "emitted");
        true
    }

    /// Routes a non-fence line through table detection, buffering it or handing
    /// it back for verbatim emission.
    ///
    /// Returns `None` when the line has been absorbed into the pending table
    /// run (`buf`), and `Some(line)` when the caller should emit it after the
    /// buffer has been flushed. `buf` holds the lines accepted by the
    /// table-detection heuristics, not proven table rows: while a run is
    /// active, any line that passes the earlier guards and contains a `|` is
    /// buffered, and [`flush`](Self::flush) decides later whether the run is a
    /// valid table before [`reflow_table`] sees it. The ordering of the
    /// guards is load-bearing — indented code blocks and block boundaries
    /// (see the inline comments) must be recognised *before* the permissive
    /// pipe heuristic, which would otherwise swallow quoted, list, or
    /// definition lines that merely contain a `|`.
    #[tracing::instrument(
        level = "trace",
        skip_all,
        fields(
            {fields::TRANSITION_NAME} = "handle_table_line",
            {fields::TRANSITION_STATE_BEFORE} = self.mode.state_name(),
            {fields::TRANSITION_EVENT} = "table_line",
            {fields::TRANSITION_OUTCOME} = tracing::field::Empty,
        )
    )]
    pub(super) fn handle_table_line(&mut self, line: String) -> Option<String> {
        // The shared classifier returns Literal for indented code, so those
        // lines must never enter table mode. A quoted pipe body is also not a
        // top-level table row.
        let classified = classify_line_with_body(&line, &ClassifyCtx::default());
        let prefix = &line[..line.len() - classified.body.len()];
        let is_quoted = prefix.contains('>');
        let line_class = classified.class;
        let is_structural_table_line =
            crate::classify_kernel::consumers::is_table_class(line_class);
        if opens_table_run(
            line_class,
            classified.body,
            is_quoted,
            is_structural_table_line,
        ) {
            debug!(
                line_len = line.len(),
                buffered_lines = self.buf.len(),
                "ProcessBuffer: table-mode on"
            );
            self.mode = BufferMode::Table;
            self.buf.push(line);
            Span::current().record(fields::TRANSITION_OUTCOME, "buffered");
            return None;
        }
        // No earlier line opened a table, so there is no run to extend or
        // flush and the caller decides what this line is. Every branch below
        // therefore starts from an active table and can flush unconditionally.
        if !matches!(self.mode, BufferMode::Table) {
            Span::current().record(fields::TRANSITION_OUTCOME, "passed");
            return Some(line);
        }
        if line.trim().is_empty() {
            self.flush();
            Span::current().record(fields::TRANSITION_OUTCOME, "released_blank");
            return Some(line);
        }
        // Recognise a new Markdown block *before* the pipe heuristic below.
        // Block markers such as `> `, `- `, or `[^id]:` may themselves contain
        // a `|`; if the pipe check ran first it would absorb such a line into
        // the table run, both corrupting the block and preventing the genuine
        // table from being reflowed (a stray non-table row makes
        // `reflow_table` bail). Flushing here keeps wrapping and table
        // detection aligned.
        //
        // Thematic breaks need no separate test: `classify_block` derives
        // `BlockKind::ThematicBreak` from the same default-context
        // classification that produced `line_class`, so every break already
        // reaches this branch.
        if classify_block(&line, LinkReferenceMatcher::production()).is_some() {
            debug!(
                line_len = line.len(),
                in_table = matches!(self.mode, BufferMode::Table),
                buffered_lines = self.buf.len(),
                "ProcessBuffer: flushing on block boundary"
            );
            self.flush();
            Span::current().record(fields::TRANSITION_OUTCOME, "released_block");
            return Some(line);
        }
        if is_indented_content_line(&line) {
            self.flush();
            Span::current().record(fields::TRANSITION_OUTCOME, "released_indented");
            return Some(line);
        }
        if line.contains('|') || is_structural_table_line {
            self.buf.push(line);
            Span::current().record(fields::TRANSITION_OUTCOME, "buffered");
            return None;
        }
        self.flush();
        Span::current().record(fields::TRANSITION_OUTCOME, "released_other");
        Some(line)
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod transition_capture;
#[cfg(test)]
mod transition_props;
#[cfg(test)]
mod transition_tests;
