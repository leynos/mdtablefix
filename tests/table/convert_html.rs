//! Tests for HTML table conversion to Markdown.

use rstest::rstest;

use super::{
    convert_html_tables,
    html_table,
    html_table_empty,
    html_table_empty_row,
    html_table_inconsistent_first_row,
    html_table_no_header,
    html_table_unclosed,
    html_table_uppercase,
    html_table_whitespace_header,
    html_table_with_attrs,
    html_table_with_colspan,
};

#[rstest(
    input,
    expected,
    case::basic(html_table(), lines_vec!["| A   | B   |", "| --- | --- |", "| 1   | 2   |"]),
    case::with_attrs(html_table_with_attrs(), lines_vec!["| A   | B   |", "| --- | --- |", "| 1   | 2   |"]),
    case::uppercase(html_table_uppercase(), lines_vec!["| A   | B   |", "| --- | --- |", "| 1   | 2   |"]),
)]
fn test_convert_html_table_standard(input: Vec<String>, expected: Vec<String>) {
    assert_eq!(
        convert_html_tables(&input),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[rstest(
    input,
    expected,
    // HTML attributes do not synthesize extra cells, even when rows differ in width.
    case::colspan(html_table_with_colspan(), lines_vec!["| A |", "| --- |", "| 1 | 2 |"]),
    case::body_colspan(
        lines_vec!["<table>", "<tr><th>A</th><th>B</th></tr>", "<tr><td colspan='2'>1</td></tr>", "</table>"],
        lines_vec!["| A | B |", "| --- | --- |", "| 1 |"]
    ),
    case::inconsistent(html_table_inconsistent_first_row(), lines_vec!["| A |", "| --- |", "| 1 | 2 |"]),
)]
fn test_convert_html_table_reduced(input: Vec<String>, expected: Vec<String>) {
    assert_eq!(
        convert_html_tables(&input),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[test]
fn test_convert_html_table_no_header() {
    let expected = lines_vec!["| A   | B   |", "| --- | --- |", "| 1   | 2   |"];
    assert_eq!(
        convert_html_tables(&html_table_no_header()),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[test]
fn test_convert_html_table_empty_row() {
    let expected = lines_vec!["|  |", "|  |", "| 1 | 2 |"];
    assert_eq!(
        convert_html_tables(&html_table_empty_row()),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[test]
fn test_convert_html_table_whitespace_header() {
    let expected = lines_vec!["|  |  |", "| --- | --- |", "| 1 | 2 |"];
    assert_eq!(
        convert_html_tables(&html_table_whitespace_header()),
        expected,
        "an empty header must retain both cells"
    );
}

#[test]
fn test_convert_html_table_empty() {
    assert!(
        convert_html_tables(&html_table_empty()).is_empty(),
        "a table without rows should emit nothing"
    );
}

#[test]
fn test_convert_html_table_unclosed_returns_original() {
    let html = html_table_unclosed();
    assert_eq!(
        convert_html_tables(&html),
        html,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[test]
fn test_convert_html_table_bold_header() {
    let input: Vec<String> = include_lines!("../data/bold_header_input.txt");
    let expected: Vec<String> = include_lines!("../data/bold_header_expected.txt");
    assert_eq!(
        convert_html_tables(&input),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}
#[test]
fn reflow_trims_cell_text_before_padding() {
    let input = lines_vec![
        "<table>",
        "<tr><th>H</th></tr>",
        "<tr><td>cell </td></tr>",
        "</table>",
    ];
    let expected = lines_vec!["| H    |", "| ---- |", "| cell |",];
    assert_eq!(
        convert_html_tables(&input),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[rstest(
    input,
    expected,
    case::multiline(
        lines_vec![
            "  <table>",
            "    <tr><th>A</th><th>B</th></tr>",
            "    <tr><td>1</td><td>2</td></tr>",
            "  </table>",
        ],
        lines_vec![
            "  | A   | B   |",
            "  | --- | --- |",
            "  | 1   | 2   |",
        ]
    ),
    case::surrounding_content(
        lines_vec![
            "  <div>before</div>",
            "  <table>",
            "    <tr><th>A</th><th>B</th></tr>",
            "    <tr><td>1</td><td>2</td></tr>",
            "  </table>",
            "  <p>after</p>",
        ],
        lines_vec![
            "  <div>before</div>",
            "  | A   | B   |",
            "  | --- | --- |",
            "  | 1   | 2   |",
            "  <p>after</p>",
        ]
    ),
)]
fn converts_indented_html_table_cases(input: Vec<String>, expected: Vec<String>) {
    assert_eq!(
        convert_html_tables(&input),
        expected,
        "HTML conversion must preserve cell contents and row boundaries"
    );
}

#[test]
fn nested_html_table_does_not_trigger_premature_flush() {
    let input = lines_vec![
        "<table>",
        "<tr><th>A</th><th>B</th></tr>",
        "<tr><td>",
        "<table>",
        "<tr><th>Inner</th></tr>",
        "<tr><td>x</td></tr>",
        "</table>",
        "</td><td>2</td></tr>",
        "</table>",
    ];
    let output = convert_html_tables(&input);
    assert!(
        output
            .iter()
            .all(|line| !line.contains("<table>") && !line.contains("</table>")),
        "nested structure must be buffered to the outermost </table> and converted as one block, \
         leaving no raw <table>/</table> markers: {output:?}"
    );
    assert!(
        output.iter().any(|line| line.starts_with('|')),
        "expected at least one Markdown table row in {output:?}"
    );
}
