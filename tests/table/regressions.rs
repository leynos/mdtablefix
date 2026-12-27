//! Regression tests using real data tables.

use rstest::rstest;

use super::{process_stream, reflow_table};

/// ADR 0001 permits splitting complete rows within a physical line. These
/// examples instead contain cells broken across physical lines. Guessing how
/// to join them would risk moving content between columns.
/// The `canonical_tables` target separately checks the reconstructed examples.
#[rstest]
#[case::logical_types(include_lines!("../data/logical_type_input.txt"))]
#[case::options(include_lines!("../data/option_table_input.txt"))]
#[case::month_seconds(include_lines!("../data/month_seconds_input.txt"))]
#[case::offsets(include_lines!("../data/offset_table_input.txt"))]
fn preserves_incomplete_physical_rows(#[case] input: Vec<String>) {
    assert_eq!(
        reflow_table(&input),
        input,
        "reflow must leave inconsistent physical rows intact"
    );
}

#[rstest]
#[case::logical_types(include_lines!("../data/logical_type_input.txt"))]
#[case::options(include_lines!("../data/option_table_input.txt"))]
fn stream_preserves_incomplete_physical_rows(#[case] input: Vec<String>) {
    // The stream wraps prose after a rejected table. Only a soft break
    // moves in the options example, between "You" and "ship".
    let expected = input
        .join("\n")
        .replace("You ship\na single binary", "You\nship a single binary");
    assert_eq!(
        process_stream(&input).join("\n"),
        expected,
        "the stream must preserve row boundaries while wrapping the prose suffix"
    );
}

#[test]
fn test_regression_complex_table() {
    let input: Vec<String> = include_lines!("../data/regression_table_input.txt");
    let expected: Vec<String> = include_lines!("../data/regression_table_expected.txt");
    assert_eq!(
        process_stream(&input),
        expected,
        "complex table geometry must be stable"
    );
}
