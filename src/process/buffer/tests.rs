//! Unit tests for the [`ProcessBuffer`](super::ProcessBuffer) table-flush
//! state machine.

use rstest::{fixture, rstest};

use super::*;
use crate::code_emphasis::fix_code_emphasis;

/// Builds a fresh, empty buffer with table substitutions disabled.
#[fixture]
fn new_buffer() -> ProcessBuffer {
    ProcessBuffer {
        out: Vec::new(),
        table_lines: Vec::new(),
        buf: Vec::new(),
        mode: BufferMode::Text,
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
        buf: Vec::new(),
        mode: BufferMode::Text,
        ellipsis: false,
        code_emphasis: true,
    }
}

fn owned(lines: &[&str]) -> Vec<String> { lines.iter().map(|l| (*l).to_string()).collect() }

fn handle_line(buffer: &mut ProcessBuffer, line: &str) -> Option<String> {
    buffer.handle_table_line(line.to_string())
}

#[rstest]
fn finish_signature_consumes_the_buffer() {
    let _: fn(ProcessBuffer) -> (Vec<String>, Vec<bool>) = ProcessBuffer::finish;
}
#[test]
fn plain_table_line_enters_table_mode() {
    let mut buffer = new_buffer();

    let passthrough = handle_line(&mut buffer, "| a | b |");

    assert!(passthrough.is_none());
    assert!(
        matches!(buffer.mode, BufferMode::Table),
        "a plain table row must enter table mode"
    );
    assert_eq!(buffer.buf, owned(&["| a | b |"]));
    assert!(buffer.out.is_empty(), "unexpected: {:?}", buffer.out);
}

#[test]
fn pipe_leading_delimiter_starts_table_mode() {
    let mut buffer = new_buffer();

    assert!(handle_line(&mut buffer, "|---|---|").is_none());
    assert!(handle_line(&mut buffer, "| a | b |").is_none());
    assert_eq!(buffer.buf, owned(&["|---|---|", "| a | b |"]));
    assert!(
        matches!(buffer.mode, BufferMode::Table),
        "a pipe-leading delimiter must enter table mode"
    );
}

#[rstest]
#[case::plain_quote("> | quoted | row |")]
#[case::indented_quote("  > | quoted | row |")]
fn quoted_table_row_does_not_enter_table_mode(
    #[case] line: &str,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    assert_eq!(handle_line(&mut buffer, line), Some(line.to_string()));
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "a quoted table row must not enter table mode"
    );
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
}

#[rstest]
#[case::four_spaces("    | not | a | table |")]
#[case::leading_tab("\t| not | a | table |")]
fn indented_code_block_line_does_not_enter_table_mode(
    #[case] line: &str,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    // Four or more columns of indentation marks an indented code block; it must
    // stay verbatim rather than entering table mode and being reflowed.
    let passthrough = handle_line(&mut buffer, line);

    assert_eq!(passthrough, Some(line.to_string()));
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "an indented code line must not enter table mode"
    );
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
}

#[test]
fn empty_line_flushes_active_table() {
    let mut buffer = new_buffer();
    handle_line(&mut buffer, "| a | b |");

    let passthrough = handle_line(&mut buffer, "");

    assert_eq!(passthrough, Some(String::new()));
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "a blank line must release the active table"
    );
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
    assert_eq!(buffer.out, owned(&["| a | b |"]));
}

#[rstest]
#[case::bullet("- item | value")]
#[case::link_reference("[ref]: url|alt")]
#[case::blockquote("> quote | with pipe")]
#[case::footnote("[^id]: note | with pipe")]
fn block_prefixed_pipe_line_flushes_table(
    #[case] block_line: &str,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    // Regression for the logic-order bug: a block marker that carries its own
    // `|` must be recognised as a new block and flush the active table run,
    // not be absorbed into it by the `line.contains('|')` continuation check.
    handle_line(&mut buffer, "| a | b |");

    let passthrough = handle_line(&mut buffer, block_line);

    assert_eq!(passthrough, Some(block_line.to_string()));
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "block boundary should leave table mode"
    );
    assert!(buffer.buf.is_empty(), "buffer should be flushed");
    // The flushed table reaches `out`; the block line itself is left for the
    // caller to handle (it is not emitted by `handle_table_line`).
    assert_eq!(buffer.out, owned(&["| a | b |"]));
}

#[rstest]
#[case::asterisks("***")]
#[case::hyphens("---")]
#[case::underscores("___")]
fn thematic_break_after_table_flushes_table(
    #[case] break_line: &str,
    #[from(new_buffer)] mut buffer: ProcessBuffer,
) {
    // A thematic break can look like a table row to the pipe heuristic, but it
    // opens its own block. It must end the table run so the break is not
    // reflowed into the table, leaving the caller to classify it.
    handle_line(&mut buffer, "| a | b |");
    handle_line(&mut buffer, "| --- | --- |");
    handle_line(&mut buffer, "| 1 | 2 |");

    let passthrough = handle_line(&mut buffer, break_line);

    assert_eq!(passthrough, Some(break_line.to_string()));
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "thematic break should end table mode"
    );
    assert!(buffer.buf.is_empty(), "buffer should be flushed");
    assert_eq!(
        buffer.out,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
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

    assert_eq!(passthrough, Some(break_line.to_string()));
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "the canonical break must end table mode"
    );
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
}

#[test]
fn plain_pipe_continuation_is_buffered() {
    let mut buffer = new_buffer();
    handle_line(&mut buffer, "| a | b |");

    // No leading pipe and not block-prefixed, but contains `|`: a genuine
    // continuation row that belongs in the table buffer.
    let passthrough = handle_line(&mut buffer, "c | d");

    assert!(passthrough.is_none());
    assert!(
        matches!(buffer.mode, BufferMode::Table),
        "a pipe continuation must keep table mode"
    );
    assert_eq!(buffer.buf, owned(&["| a | b |", "c | d"]));
    assert!(buffer.out.is_empty(), "unexpected: {:?}", buffer.out);
}

#[test]
fn flush_empty_buffer_is_noop() {
    let mut buffer = new_buffer();
    buffer.mode = BufferMode::Table;

    buffer.flush();

    assert!(buffer.out.is_empty(), "unexpected: {:?}", buffer.out);
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
    // The empty-buffer guard returns before resetting `mode`, so the call
    // genuinely changes nothing.
    assert!(
        matches!(buffer.mode, BufferMode::Table),
        "flush on an empty buffer must leave table mode untouched"
    );
}

#[test]
fn flush_non_table_emits_lines_verbatim() {
    let mut buffer = new_buffer();
    buffer.buf = owned(&["plain text", "more text"]);
    buffer.mode = BufferMode::Text;

    buffer.flush();

    assert_eq!(buffer.out, owned(&["plain text", "more text"]));
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
}

#[test]
fn flush_table_passes_lines_through_reflow() {
    let input = owned(&["| a | b |", "| --- | --- |", "| 1 | 2 |"]);
    let mut buffer = new_buffer();
    buffer.buf = input.clone();
    buffer.mode = BufferMode::Table;

    buffer.flush();

    let expected = owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]);
    assert_eq!(buffer.out, expected);
    assert_eq!(buffer.out, reflow_table(&input));
    assert_ne!(buffer.out, input, "reflow should normalize column widths");
    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "reflowing a valid table must leave text mode"
    );
}

#[rstest]
fn finish_flushes_a_table_that_ends_at_end_of_input(#[from(new_buffer)] mut buffer: ProcessBuffer) {
    assert!(handle_line(&mut buffer, "| a | b |").is_none());
    assert!(handle_line(&mut buffer, "| --- | --- |").is_none());
    assert!(handle_line(&mut buffer, "| 1 | 2 |").is_none());

    let (result, table_markers) = buffer.finish();

    assert_eq!(
        result,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
    );
    assert_eq!(table_markers, vec![true; result.len()]);
}

#[test]
fn flush_repairs_code_emphasis_before_reflow() {
    let input = owned(&[
        "| cell |",
        "| ---- |",
        "| `StepContext`** Enhancement (in **`context.rs`**)** |",
    ]);
    let mut buffer = new_buffer();
    buffer.buf = input.clone();
    buffer.mode = BufferMode::Table;
    buffer.code_emphasis = true;

    buffer.flush();

    let expected = reflow_table(&fix_code_emphasis(&input));
    assert_eq!(buffer.out, expected);
    assert_ne!(buffer.out, reflow_table(&input));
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
    new_buffer_with_code_emphasis.buf = input.clone();
    new_buffer_with_code_emphasis.mode = BufferMode::Table;

    new_buffer_with_code_emphasis.flush();

    assert_eq!(
        new_buffer_with_code_emphasis.out,
        reflow_table(&fix_code_emphasis(&input))
    );
}

#[test]
fn table_continuation_then_block_line_splits_correctly() {
    let mut buffer = new_buffer();

    assert!(handle_line(&mut buffer, "| a | b |").is_none());
    assert!(handle_line(&mut buffer, "| --- | --- |").is_none());
    assert!(handle_line(&mut buffer, "| 1 | 2 |").is_none());
    // A block-prefixed line bearing a pipe ends the table run.
    assert_eq!(
        handle_line(&mut buffer, "- note | x"),
        Some("- note | x".to_string())
    );

    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "a block-prefixed line must leave text mode"
    );
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
    assert_eq!(
        buffer.out,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
    );
}

#[test]
fn table_followed_by_indented_pipe_line_flushes_table() {
    let mut buffer = new_buffer();

    assert!(handle_line(&mut buffer, "| a | b |").is_none());
    assert!(handle_line(&mut buffer, "| --- | --- |").is_none());
    assert!(handle_line(&mut buffer, "| 1 | 2 |").is_none());
    assert_eq!(
        handle_line(&mut buffer, "    | indented | code |"),
        Some("    | indented | code |".to_string())
    );

    assert!(
        matches!(buffer.mode, BufferMode::Text),
        "an indented pipe line must leave text mode"
    );
    assert!(buffer.buf.is_empty(), "unexpected: {:?}", buffer.buf);
    assert_eq!(
        buffer.out,
        owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]),
    );
}
