//! Tests for the `reflow_table` function.

use rstest::rstest;

use super::{
    broken_table,
    escaped_pipe_table,
    header_table,
    indented_table,
    malformed_table,
    reflow_table,
};

#[rstest]
fn test_reflow_basic(broken_table: Vec<String>) {
    let expected = lines_vec!["| A | B |", "| 1 | 2 |", "| 3 | 4 |"];
    assert_eq!(
        reflow_table(&broken_table),
        expected,
        "reflow must preserve the expected rows and column widths"
    );
}

#[rstest]
fn test_reflow_malformed_returns_original(malformed_table: Vec<String>) {
    assert_eq!(
        reflow_table(&malformed_table),
        malformed_table,
        "reflow must preserve the expected rows and column widths"
    );
}

#[rstest]
fn test_reflow_preserves_header(header_table: Vec<String>) {
    let expected = lines_vec![
        "| A   | B   |",
        "| --- | --- |",
        "| 1   | 2   |",
        "| 3   | 4   |"
    ];
    assert_eq!(
        reflow_table(&header_table),
        expected,
        "reflow must preserve the expected rows and column widths"
    );
}

#[rstest]
fn test_reflow_handles_escaped_pipes(escaped_pipe_table: Vec<String>) {
    let expected = lines_vec!["| X      | Y |", "| a \\| b | 1 |", "| 2      | 3 |"];
    assert_eq!(
        reflow_table(&escaped_pipe_table),
        expected,
        "reflow must preserve the expected rows and column widths"
    );
}

#[rstest]
fn test_reflow_preserves_indentation(indented_table: Vec<String>) {
    let expected = lines_vec!["  | I | J |", "  | 1 | 2 |", "  | 3 | 4 |"];
    assert_eq!(
        reflow_table(&indented_table),
        expected,
        "reflow must preserve the expected rows and column widths"
    );
}
