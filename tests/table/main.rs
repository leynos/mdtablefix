//! Integration tests for table reflow and HTML table conversion.
//!
//! This module provides comprehensive test coverage for the table processing
//! functionality in `mdtablefix`, including Markdown table reflowing and
//! HTML-to-Markdown conversion.
//!
//! The module is organized into focused submodules:
//! - `reflow`: Tests for `reflow_table` covering basic reflow, malformed tables, header
//!   preservation, escaped pipes and indentation.
//! - `process_stream_tests`: Tests for `process_stream` verifying normalization of various HTML
//!   table variants and handling of multiple tables.
//! - `uniform`: Regression tests ensuring uniform column widths after reflowing.
//! - `convert_html`: Parameterized tests for HTML table conversion edge cases.
//! - `regressions`: Real-world data validation tests.
//!
//! Each test uses fixtures defined in this module to ensure consistent test data
//! across different scenarios whilst avoiding duplication.

use mdtablefix::{convert_html_tables, process_stream, reflow_table};
use rstest::fixture;

#[macro_use]
#[path = "../common/mod.rs"]
mod common;
#[path = "../support/fixtures.rs"]
mod fixtures;
use fixtures::broken_table;

/// Supplies the malformed table fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn malformed_table() -> Vec<String> { lines_vec!["| A | |", "| 1 | 2 | 3 |"] }

/// Supplies the header table fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn header_table() -> Vec<String> {
    lines_vec!["| A | B |    |", "| --- | --- |", "| 1 | 2 |  | 3 | 4 |"]
}

/// Supplies the escaped pipe table fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn escaped_pipe_table() -> Vec<String> {
    lines_vec!["| X | Y |    |", "| a \\| b | 1 |  | 2 | 3 |"]
}

/// Supplies the indented table fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn indented_table() -> Vec<String> { lines_vec!["  | I | J |    |", "  | 1 | 2 |  | 3 | 4 |"] }

/// Supplies the HTML table fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table() -> Vec<String> {
    lines_vec![
        "<table>",
        "<tr><th>A</th><th>B</th></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table with attrs fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_with_attrs() -> Vec<String> {
    lines_vec![
        "<table class=\"x\">",
        "<tr><th>A</th><th>B</th></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table with colspan fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_with_colspan() -> Vec<String> {
    lines_vec![
        "<table>",
        "<tr><th colspan=\"2\">A</th></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table no header fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_no_header() -> Vec<String> {
    lines_vec![
        "<table>",
        "<tr><td>A</td><td>B</td></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table empty row fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_empty_row() -> Vec<String> {
    lines_vec![
        "<table>",
        "<tr></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table whitespace header fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_whitespace_header() -> Vec<String> {
    lines_vec![
        "<table>",
        "<tr><td>  </td><td>  </td></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table inconsistent first row fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_inconsistent_first_row() -> Vec<String> {
    lines_vec![
        "<table>",
        "<tr><td>A</td></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</table>",
    ]
}

/// Supplies the HTML table empty fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_empty() -> Vec<String> { lines_vec!["<table></table>"] }

/// Supplies the HTML table unclosed fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_unclosed() -> Vec<String> { lines_vec!["<table>", "<tr><td>1</td></tr>"] }

/// Supplies the HTML table uppercase fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_uppercase() -> Vec<String> {
    lines_vec![
        "<TABLE>",
        "<tr><th>A</th><th>B</th></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</TABLE>",
    ]
}

/// Supplies the HTML table mixed case fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn html_table_mixed_case() -> Vec<String> {
    lines_vec![
        "<TaBlE>",
        "<tr><th>A</th><th>B</th></tr>",
        "<tr><td>1</td><td>2</td></tr>",
        "</TaBlE>",
    ]
}

/// Supplies the multiple tables fixture.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn multiple_tables() -> Vec<String> {
    lines_vec!["| A | B |", "| 1 | 22 |", "", "| X | Y |", "| 3 | 4 |"]
}

mod convert_html;
mod process_stream_tests;
mod reflow;
mod regressions;
mod uniform;
