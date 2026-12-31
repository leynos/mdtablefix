//! Unit tests for the [`ProcessBuffer`](super::ProcessBuffer) table-flush
//! state machine.

use rstest::{fixture, rstest};

use super::*;
use crate::code_emphasis::fix_code_emphasis;

mod release;

/// Builds a fresh, empty buffer with table substitutions disabled.
#[fixture]
fn new_buffer() -> ProcessBuffer {
    ProcessBuffer {
        out: Vec::new(),
        table_lines: Vec::new(),
        table: TableRun::Streaming,
        ellipsis: false,
        code_emphasis: false,
    }
}

/// Builds a fresh buffer with code-emphasis substitution enabled.
#[fixture]
fn new_buffer_with_code_emphasis() -> ProcessBuffer {
    ProcessBuffer {
        out: Vec::new(),
        table_lines: Vec::new(),
        table: TableRun::Streaming,
        ellipsis: false,
        code_emphasis: true,
    }
}

fn owned(lines: &[&str]) -> Vec<String> { lines.iter().map(|l| (*l).to_string()).collect() }

fn handle_line(buffer: &mut ProcessBuffer, line: &str) -> Option<String> {
    buffer.handle_table_line(line.to_string())
}

/// A static Markdown line whose block behavior is exercised at a table boundary.
#[derive(Clone, Copy, Debug)]
struct TableBoundaryLine(&'static str);

impl TableBoundaryLine {
    fn as_str(self) -> &'static str { self.0 }
}

fn assert_table_state(buffer: &ProcessBuffer, lines: Option<&[&str]>, reason: &str) {
    let expected = lines.map_or(TableRun::Streaming, |lines| {
        assert!(
            !lines.is_empty(),
            "an active table run must have a first candidate line",
        );
        let mut candidate = NonEmptyTableLines::new(lines[0].to_string());
        for line in &lines[1..] {
            candidate.push((*line).to_string());
        }
        TableRun::Buffering(candidate)
    });
    assert_eq!(buffer.table, expected, "{reason}");
}

fn buffer_table_lines(buffer: &mut ProcessBuffer, lines: &[String]) {
    for line in lines {
        assert_eq!(
            handle_line(buffer, line),
            None,
            "accepted table candidate should remain buffered until flush",
        );
    }
}

#[rstest]
fn finish_signature_consumes_the_buffer() {
    let _: fn(ProcessBuffer) -> (Vec<String>, Vec<bool>) = ProcessBuffer::finish;
}
#[test]
fn plain_table_line_enters_table_mode() {
    let mut buffer = new_buffer();

    let passthrough = handle_line(&mut buffer, "| a | b |");

    assert_eq!(passthrough, None, "table-shaped input should be buffered");
    assert_table_state(
        &buffer,
        Some(&["| a | b |"]),
        "table entry should carry its first line",
    );
    assert!(
        buffer.out.is_empty(),
        "table-shaped input should not emit before flush"
    );
}

#[test]
fn pipe_leading_delimiter_starts_table_mode() {
    let mut buffer = new_buffer();

    assert_eq!(
        handle_line(&mut buffer, "|---|---|"),
        None,
        "delimiter should start table buffering",
    );
    assert_eq!(
        handle_line(&mut buffer, "| a | b |"),
        None,
        "row should extend table buffering",
    );
    assert_table_state(
        &buffer,
        Some(&["|---|---|", "| a | b |"]),
        "table state should own every accepted candidate line",
    );
}

#[rstest]
#[case::plain_quote(TableBoundaryLine("> | quoted | row |"))]
#[case::indented_quote(TableBoundaryLine("  > | quoted | row |"))]
fn quoted_table_row_does_not_enter_table_mode(
    #[case] line: TableBoundaryLine,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    assert_eq!(
        handle_line(&mut buffer, line.as_str()),
        Some(line.as_str().to_string()),
        "quoted rows should remain with the caller",
    );
    assert_table_state(&buffer, None, "quoted rows must not start a table run");
}

#[rstest]
#[case::four_spaces(TableBoundaryLine("    | not | a | table |"))]
#[case::leading_tab(TableBoundaryLine("\t| not | a | table |"))]
fn indented_code_block_line_does_not_enter_table_mode(
    #[case] line: TableBoundaryLine,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    // Four or more columns of indentation marks an indented code block; it must
    // stay verbatim rather than entering table mode and being reflowed.
    let passthrough = handle_line(&mut buffer, line.as_str());

    assert_eq!(
        passthrough,
        Some(line.as_str().to_string()),
        "indented code should remain with the caller",
    );
    assert_table_state(&buffer, None, "indented code must not start a table run");
}

#[test]
fn empty_line_flushes_active_table() {
    let mut buffer = new_buffer();
    handle_line(&mut buffer, "| a | b |");

    let passthrough = handle_line(&mut buffer, "");

    assert_eq!(
        passthrough,
        Some(String::new()),
        "blank line should pass through"
    );
    assert_table_state(
        &buffer,
        None,
        "blank line should flush the active table run",
    );
    assert_eq!(
        buffer.out,
        owned(&["| a | b |"]),
        "flush should preserve the lone candidate"
    );
}

#[rstest]
#[case::bullet(TableBoundaryLine("- item | value"))]
#[case::link_reference(TableBoundaryLine("[ref]: url|alt"))]
#[case::blockquote(TableBoundaryLine("> quote | with pipe"))]
#[case::footnote(TableBoundaryLine("[^id]: note | with pipe"))]
fn block_prefixed_pipe_line_flushes_table(
    #[case] block_line: TableBoundaryLine,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    // Regression for the logic-order bug: a block marker that carries its own
    // `|` must be recognised as a new block and flush the active table run,
    // not be absorbed into it by the `line.contains('|')` continuation check.
    handle_line(&mut buffer, "| a | b |");

    let passthrough = handle_line(&mut buffer, block_line.as_str());

    assert_eq!(
        passthrough,
        Some(block_line.as_str().to_string()),
        "block boundary should remain with the caller",
    );
    assert_table_state(
        &buffer,
        None,
        "block boundary should flush the active table run",
    );
    // The flushed table reaches `out`; the block line itself is left for the
    // caller to handle (it is not emitted by `handle_table_line`).
    assert_eq!(
        buffer.out,
        owned(&["| a | b |"]),
        "table candidate should flush before the block"
    );
}

#[rstest]
#[case::asterisks(TableBoundaryLine("***"))]
#[case::hyphens(TableBoundaryLine("---"))]
#[case::underscores(TableBoundaryLine("___"))]
fn thematic_break_after_table_flushes_table(
    #[case] break_line: TableBoundaryLine,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    // A thematic break can look like a table row to the pipe heuristic, but it
    // opens its own block. It must end the table run so the break is not
    // reflowed into the table, leaving the caller to classify it.
    handle_line(&mut buffer, "| a | b |");
    handle_line(&mut buffer, "| --- | --- |");
    handle_line(&mut buffer, "| 1 | 2 |");

    let passthrough = handle_line(&mut buffer, break_line.as_str());

    assert_eq!(
        passthrough,
        Some(break_line.as_str().to_string()),
        "thematic break should remain with the caller",
    );
    assert_table_state(
        &buffer,
        None,
        "thematic break should flush the active table run",
    );
    assert_eq!(
        buffer.out,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
        "thematic break should follow the reflowed table",
    );
}

/// The exact break emitted by `format_breaks` must terminate table buffering.
#[rstest]
fn canonical_break_after_table_flushes_table(#[from(new_buffer)] mut buffer: ProcessBuffer) {
    handle_line(&mut buffer, "| a | b |");
    handle_line(&mut buffer, "| --- | --- |");
    handle_line(&mut buffer, "| 1 | 2 |");
    let break_line = crate::breaks::canonical_break();

    let passthrough = handle_line(&mut buffer, break_line);

    assert_eq!(
        passthrough,
        Some(break_line.to_string()),
        "canonical break should remain with the caller",
    );
    assert_table_state(
        &buffer,
        None,
        "canonical break should flush the active table run",
    );
}

#[test]
fn plain_pipe_continuation_is_buffered() {
    let mut buffer = new_buffer();
    handle_line(&mut buffer, "| a | b |");

    // No leading pipe and not block-prefixed, but contains `|`: a genuine
    // continuation row that belongs in the table buffer.
    let passthrough = handle_line(&mut buffer, "c | d");

    assert_eq!(passthrough, None, "pipe continuation should be buffered");
    assert_table_state(
        &buffer,
        Some(&["| a | b |", "c | d"]),
        "pipe continuation should extend the pending table candidate",
    );
    assert!(
        buffer.out.is_empty(),
        "pending table lines should not emit early"
    );
}

#[test]
fn flush_repairs_code_emphasis_before_reflow() {
    let input = owned(&[
        "| cell |",
        "| ---- |",
        "| `StepContext`** Enhancement (in **`context.rs`**)** |",
    ]);
    let mut buffer = new_buffer();
    buffer.code_emphasis = true;
    buffer_table_lines(&mut buffer, &input);

    buffer.flush();

    let expected = reflow_table(&fix_code_emphasis(&input));
    assert_eq!(
        buffer.out, expected,
        "code emphasis must be repaired before table reflow",
    );
    assert_ne!(
        buffer.out,
        reflow_table(&input),
        "code-emphasis repair should affect the table cell before reflow",
    );
}

#[rstest]
fn flush_table_applies_code_emphasis_before_reflow(
    mut new_buffer_with_code_emphasis: ProcessBuffer,
) {
    let input = owned(&[
        "| Name  | Notes                      |",
        "| ----- | -------------------------- |",
        "| alpha | Use *`cargo test`* to run. |",
    ]);
    buffer_table_lines(&mut new_buffer_with_code_emphasis, &input);

    new_buffer_with_code_emphasis.flush();

    assert_eq!(
        new_buffer_with_code_emphasis.out,
        reflow_table(&fix_code_emphasis(&input)),
        "code-emphasis repair should precede table reflow",
    );
}

#[test]
fn table_continuation_then_block_line_splits_correctly() {
    let mut buffer = new_buffer();

    buffer_table_lines(
        &mut buffer,
        &owned(&["| a | b |", "| --- | --- |", "| 1 | 2 |"]),
    );
    // A block-prefixed line bearing a pipe ends the table run.
    assert_eq!(
        handle_line(&mut buffer, "- note | x"),
        Some("- note | x".to_string())
    );

    assert_table_state(&buffer, None, "block line should close the table run");
    assert_eq!(
        buffer.out,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
        "block line should follow the flushed table",
    );
}

#[test]
fn table_followed_by_indented_pipe_line_flushes_table() {
    let mut buffer = new_buffer();

    buffer_table_lines(
        &mut buffer,
        &owned(&["| a | b |", "| --- | --- |", "| 1 | 2 |"]),
    );
    assert_eq!(
        handle_line(&mut buffer, "    | indented | code |"),
        Some("    | indented | code |".to_string()),
        "indented code should remain outside the table run",
    );

    assert_table_state(&buffer, None, "indented code should close the table run");
    assert_eq!(
        buffer.out,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
        "indented code should follow the flushed table",
    );
}
