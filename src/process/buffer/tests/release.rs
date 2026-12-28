//! Candidate release, table rendering, and final output ordering.

use super::*;

#[test]
fn flush_without_a_candidate_leaves_streaming_state_unchanged() {
    let mut buffer = new_buffer();

    buffer.flush();

    assert!(
        buffer.out.is_empty(),
        "flushing an empty stream should not emit output"
    );
    assert_table_state(
        &buffer,
        None,
        "flush without a candidate should keep streaming state",
    );
}

#[test]
fn flush_rejected_candidate_emits_lines_verbatim() {
    let mut buffer = new_buffer();
    let candidate = "| tee /tmp/test.log";
    assert_eq!(
        handle_line(&mut buffer, candidate),
        None,
        "pipe-prefixed candidate should be buffered before validation",
    );

    buffer.flush();

    assert_eq!(
        buffer.out,
        owned(&[candidate]),
        "invalid one-cell candidate should be emitted verbatim",
    );
    assert_eq!(
        buffer.table_lines,
        vec![false],
        "rejected candidate must not be marked as a table",
    );
    assert_table_state(&buffer, None, "flush should close the candidate state");
}

#[test]
fn flush_table_passes_lines_through_reflow() {
    let input = owned(&["| a | b |", "| --- | --- |", "| 1 | 2 |"]);
    let mut buffer = new_buffer();
    buffer_table_lines(&mut buffer, &input);

    buffer.flush();

    let expected = owned(&["| a   | b   |", "| --- | --- |", "| 1   | 2   |"]);
    assert_eq!(
        buffer.out, expected,
        "flush should normalize table column widths",
    );
    assert_eq!(
        buffer.out,
        reflow_table(&input),
        "flush should use the table reflow pipeline",
    );
    assert_ne!(buffer.out, input, "reflow should normalize column widths");
    assert_table_state(&buffer, None, "flush should close the candidate state");
    assert_eq!(
        buffer.table_lines,
        vec![true; expected.len()],
        "reflowed output must retain table markers",
    );
}

#[rstest]
fn finish_flushes_a_table_that_ends_at_end_of_input(#[from(new_buffer)] mut buffer: ProcessBuffer) {
    buffer_table_lines(&mut buffer, &owned(&["| earlier |"]));
    buffer.push_verbatim("between");
    buffer_table_lines(
        &mut buffer,
        &owned(&["| a | b |", "| --- | --- |", "| 1 | 2 |"]),
    );

    let (result, table_markers) = buffer.finish();

    assert_eq!(
        result,
        owned(&[
            "| earlier |",
            "between",
            "| a   | b   |",
            "| --- | --- |",
            "| 1   | 2   |"
        ]),
        "finish should flush and reflow a table at end of input",
    );
    assert_eq!(
        table_markers,
        vec![false, false, true, true, true],
        "finish should preserve table markers for every output line",
    );
}
