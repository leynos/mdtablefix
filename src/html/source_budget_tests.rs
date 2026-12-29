//! Public conversion boundaries and the pre-buffering refusal transition.

use super::{HtmlTableState, convert_html_tables};

#[test]
fn over_budget_prefix_is_released_before_the_outer_close() {
    let mut state = HtmlTableState::default();
    let mut out = Vec::new();
    state.push_html_line("<table>", &mut out);
    let excess = "x".repeat(8 * 1024 * 1024);
    state.push_html_line(&excess, &mut out);
    assert!(
        state.buf.is_empty(),
        "the oversized prefix must be released"
    );
    assert!(state.in_html(), "the rejected block is still open");
    assert_eq!(out.len(), 2, "both lines must already be in the output");
    state.push_html_line("<table></table>", &mut out);
    assert_eq!(out.len(), 3, "a nested table must bypass buffering");
}

#[rstest::rstest]
#[case(0)]
#[case(1)]
fn source_limit_counts_joining_newlines_before_conversion(#[case] extra: usize) {
    let first = "<table><!--";
    let last = "--><tr><td>cell</td></tr></table>";
    let bytes = 8 * 1024 * 1024 + extra - first.len() - last.len() - 2;
    let input = [first.to_owned(), "x".repeat(bytes), last.to_owned()];
    let output = convert_html_tables(&input);
    if extra == 0 {
        assert_eq!(output, ["| cell |"], "exactly 8 MiB must convert");
    } else {
        assert!(output == input, "one excess byte must preserve the block");
    }
}

#[test]
fn rejected_outer_table_keeps_nested_tables_raw_then_resumes_conversion() {
    let table = "<table><tr><td>next</td></tr></table>";
    let mut input = vec![
        "<table>".to_owned(),
        "x".repeat(8 * 1024 * 1024),
        "<svg><![CDATA[</table>]]></svg>".to_owned(),
        "<svg><![CDATA[".to_owned(),
        "</table>".to_owned(),
        "]]></svg>".to_owned(),
        "```".to_owned(),
        "```".to_owned(),
        "<!-- </table> -->".to_owned(),
        "<script>const text = '</table>';</script>".to_owned(),
        "<!--".to_owned(),
        "</table>".to_owned(),
        "-->".to_owned(),
        "<tr title='a > </table>'>".to_owned(),
        "<td title=\"quoted".to_owned(),
        "</table>\"></td></tr>".to_owned(),
        table.to_owned(),
        "</table>".to_owned(),
        table.to_owned(),
    ];
    let output = convert_html_tables(&input);
    let _ = input.pop();
    input.push("| next |".to_owned());
    assert!(output == input, "only the following sibling should convert");
}

#[test]
fn over_budget_padded_layout_preserves_html_instead_of_compact_markdown() {
    let source = format!(
        "<table><tr><th>{}</th></tr>{}</table>",
        "w".repeat(8192),
        "<tr><td>x</td></tr>".repeat(8192)
    );
    let input = [source];
    assert!(
        convert_html_tables(&input) == input,
        "refused layout must keep its HTML"
    );
}

#[test]
fn repeated_indent_exhausts_the_shared_sibling_allowance() {
    let table = format!("<table>{}</table>", "<tr><td>x</td></tr>".repeat(4100));
    let input = [format!("{}{table}{table}", " ".repeat(8192))];
    assert!(
        convert_html_tables(&input) == input,
        "both siblings must fall back together"
    );
}

#[test]
fn alternating_blank_rows_survive_in_order() {
    let source = format!(
        "<table><tr><th>key</th></tr>{}</table>",
        "<tr><td>val</td></tr><tr><td></td></tr>".repeat(15_000)
    );
    let output = convert_html_tables(&[source]);
    assert_eq!(output.len(), 30_002, "retain every row and the delimiter");
    assert!(
        output.iter().skip(2).enumerate().all(|(index, row)| {
            row == if index.is_multiple_of(2) {
                "| val |"
            } else {
                "|     |"
            }
        }),
        "each blank must follow its filled row"
    );
}

#[test]
fn excessive_dom_nodes_preserve_the_whole_block() {
    let source = format!(
        "<table><tr><td>x</td></tr></table>{}",
        "<i></i>".repeat(262_144)
    );
    let input = [source];
    assert!(
        convert_html_tables(&input) == input,
        "all nodes share the block allowance"
    );
}

#[test]
fn template_fragment_counts_towards_the_depth_limit() {
    let source = format!(
        "<table><tr><td>cell<template>{}hidden{}</template></td></tr></table>",
        "<div>".repeat(128),
        "</div>".repeat(128)
    );
    let input = [source];
    assert!(
        convert_html_tables(&input) == input,
        "deep template content must refuse conversion"
    );
}

#[rstest::rstest]
#[case::ordinary("B|C".to_owned())]
#[case::dense("x|".repeat(4096))]
fn nested_pipes_remain_in_one_cell(#[case] payload: String) {
    let source =
        format!("<table><tr><td>A<table><tr><td>{payload}</td></tr></table> D</td></tr></table>");
    let output = convert_html_tables(&[source]);
    assert_eq!(output.len(), 1, "only the enclosing row should be emitted");
    let row = output.first().expect("enclosing row");
    assert_eq!(
        crate::split_cells(row),
        [format!("A {payload} D")],
        "payload pipes must stay literal"
    );
}

#[test]
fn multiline_table_tags_include_their_terminators() {
    let source = [
        "<table",
        " class='a>b'>",
        "<tr><td>cell</td></tr></table",
        ">",
    ];
    assert_eq!(
        convert_html_tables(&source.map(String::from)),
        ["| cell |"],
        "both halves of each tag belong to the same table"
    );
}

#[test]
fn markdown_fences_still_exclude_table_examples() {
    let input = ["```html", "<table><tr><td>example</td></tr></table>", "```"].map(String::from);
    assert_eq!(
        convert_html_tables(&input),
        input,
        "an enclosing Markdown fence must protect the HTML example"
    );
}

#[rstest::rstest]
#[case(r"B\|C")]
#[case(r"B\\|C")]
#[case("B&#92;&#124;C")]
fn ambiguous_pipe_escapes_preserve_the_source_block(#[case] payload: &str) {
    let input = [
        "<table><tr><th>Title</th></tr>".to_owned(),
        format!("<tr><td><table><tr><td>{payload}</td></tr></table></td></tr>"),
        "</table>".to_owned(),
    ];
    assert_eq!(
        convert_html_tables(&input),
        input,
        "keep the original HTML rather than risk losing a literal backslash"
    );
}
