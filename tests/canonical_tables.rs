//! Check every pipe-prefixed table in expected documents against its rendering.
//! The legacy golden file retains the source delimiter width in the month regression.
//! Canonical tables carry only payloads and alignments, so that one column shrinks.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use mdtablefix::table::canonical::{canonical_parse, canonical_render};
use rstest::rstest;

/// Collect each expected table with its source name for failure diagnostics.
/// A document containing two tables contributes two separate runs.
fn fixture_tables() -> std::io::Result<Vec<(String, Vec<String>)>> {
    let path = Utf8Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data");
    let fixtures = Dir::open_ambient_dir(path, ambient_authority())?;
    let mut tables = Vec::new();
    for entry in fixtures.entries()? {
        let name = entry?.file_name()?;
        if !name.ends_with("_expected.txt") && !name.ends_with(".expected.md") {
            continue;
        }
        let text = fixtures.read_to_string(&name)?;
        let lines: Vec<_> = text.lines().map(String::from).collect();
        for run in table_runs(&lines) {
            tables.push((name.clone(), run.to_vec()));
        }
    }
    Ok(tables)
}

#[test]
fn expected_tables_render_exactly() {
    let tables = fixture_tables().expect("read the expected table corpus");
    for (name, run) in &tables {
        let table = canonical_parse(run).unwrap_or_else(|| panic!("Invalid table in {name}"));
        let rendered = canonical_render(&table);
        assert_eq!(canonical_parse(&rendered), Some(table), "{name}");
        if name != "month_seconds_expected.txt" {
            assert_eq!(&rendered, run, "{name}");
        }
    }
    for required in [
        "canonical_cjk_width_expected.txt",
        "canonical_escaped_pipes_expected.txt",
        "month_seconds_expected.txt",
    ] {
        assert!(
            tables.iter().any(|(name, _)| name == required),
            "Missing {required}"
        );
    }
    assert!(tables.len() >= 10, "Incomplete table corpus");
}

fn check_month_expansion(mut expanded: Vec<String>, source: &[String]) {
    assert_eq!(
        expanded
            .get(1)
            .expect("rendered month table has a delimiter"),
        "| --------- | ---------: |",
        "September sets the nine-column maximum"
    );
    // Restore the two columns after the nine-character maximum (September).
    for (index, line) in expanded.iter_mut().enumerate() {
        line.insert_str(11, if index == 1 { "--" } else { "  " });
    }
    assert_eq!(expanded, source, "only the two source columns may differ");
}

fn table_runs(lines: &[String]) -> impl Iterator<Item = &[String]> {
    lines
        .split(|line| !line.starts_with('|'))
        .filter(|run| !run.is_empty())
}

fn document(text: &str) -> Vec<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .map(String::from)
        .collect()
}

#[rstest]
#[case::regression(include_str!("data/regression_table_input.txt"), include_str!("data/regression_table_expected.txt"))]
#[case::renumber(include_str!("data/renumber_paragraph_restart_input.txt"), include_str!("data/renumber_paragraph_restart_expected.txt"))]
#[case::cli(include_str!("data/cli-output-parity.dat"), include_str!("data/cli-output-parity.expected.md"))]
fn source_tables_match_expected_runs(#[case] input: &str, #[case] expected: &str) {
    let source = document(input);
    let output = document(expected);
    let actual: Vec<_> = table_runs(&source)
        .map(|run| canonical_render(&canonical_parse(run).expect("well-formed source table")))
        .collect();
    assert!(
        !actual.is_empty(),
        "fixture must exercise at least one source table"
    );
    assert_eq!(
        actual,
        table_runs(&output).collect::<Vec<_>>(),
        "source table rendering"
    );
}

#[rstest]
#[case::logical_type("logical_type", include_str!("data/logical_type_input.txt"), include_str!("data/logical_type_expected.txt"))]
#[case::offset_table("offset_table", include_str!("data/offset_table_input.txt"), include_str!("data/offset_table_expected.txt"))]
#[case::option_table("option_table", include_str!("data/option_table_input.txt"), include_str!("data/option_table_expected.txt"))]
#[case::month_seconds("month_seconds", include_str!("data/month_seconds_input.txt"), include_str!("data/month_seconds_expected.txt"))]
#[case::bold_header("bold_header", include_str!("data/bold_header_input.txt"), include_str!("data/bold_header_expected.txt"))]

fn recovered_sources_match_expected_tables(
    #[case] name: &str,
    #[case] input: &str,
    #[case] expected: &str,
) {
    let source = document(input);
    let recovered = if name == "bold_header" {
        mdtablefix::convert_html_tables(&source)
    } else {
        // These historical inputs predate the conservative reflow policy
        // (#583). Each adjacent pair of borders starts a new logical row.
        // The offset fixture also escapes a wrapped run of delimiter dashes.
        let unfolded = source
            .join(" ")
            .replace("| |", "|\n|")
            .replace("\\---", "---");
        document(&unfolded)
    };
    let output = document(expected);
    let table = canonical_parse(&recovered).expect("recovered source is a table");
    let rendered = canonical_render(&table);
    if name == "month_seconds" {
        check_month_expansion(rendered, &output);
    } else {
        assert_eq!(rendered, output, "canonical rendering for {name}");
    }
}

// These documents have no canonical golden output. Test complete runs only.
// T5 starts with a delimiter and the CLI matrix flattens a table onto one line.
#[rstest]
#[case(include_str!("data/document/bom_crlf_clean.dat"))]
#[case(include_str!("data/document/bom_ragged.dat"))]
#[case(include_str!("data/document/crlf_clean.dat"))]
#[case(include_str!("data/document/crlf_ragged.dat"))]
#[case(include_str!("data/document/mixed_crlf_majority.dat"))]
#[case(include_str!("data/document/mixed_in_fence.dat"))]
#[case(include_str!("data/document/mixed_lf_majority.dat"))]
#[case(include_str!("data/document/no_trailing_newline.dat"))]
#[case(include_str!("data/idempotence/T1_delimiter_then_break.dat"))]
#[case(include_str!("data/idempotence/T2_delimiter_then_break_terminated.dat"))]
#[case(include_str!("data/idempotence/T3_leading_prose.dat"))]
#[case(include_str!("data/idempotence/T4_trailing_body_row.dat"))]
#[case(include_str!("data/idempotence/T6_prose_between.dat"))]
#[case(include_str!("data/idempotence/T7_body_row_then_break.dat"))]
#[case(include_str!("data/numstat/table_replacement.after.dat"))]
#[case(include_str!("data/numstat/table_replacement.before.dat"))]
#[case(include_str!("data/issue_563_table_input.txt"))]
#[case(include_str!("data/issue_582_empty_table_row_input.txt"))]
fn unpaired_source_tables_round_trip(#[case] text: &str) {
    let lines = document(text);
    let mut runs = table_runs(&lines).filter(|run| run.len() >= 2).peekable();
    assert!(runs.peek().is_some(), "missing table in {text:?}");
    for run in runs {
        let table = canonical_parse(run).expect("complete source table");
        assert_eq!(
            canonical_parse(&canonical_render(&table)),
            Some(table),
            "run {run:?}"
        );
    }
}

#[test]
fn ambiguous_final_pipe_becomes_unambiguous_after_rendering() {
    let raw = r"a\\|";
    let table = canonical_parse(&[raw.to_owned(), "---".to_owned()]).expect("one column");
    let first_row = table.rows.first().expect("canonical table has a header");
    assert_eq!(
        first_row.as_slice(),
        [r"a\|"],
        "immediate escape wins in the canonical scanner"
    );
    assert_eq!(
        mdtablefix::split_cells(raw),
        [r"a\\"],
        "production strips the even-parity border"
    );
    let rendered = canonical_render(&table);
    assert_eq!(
        mdtablefix::split_cells(rendered.first().expect("rendered table has a header")),
        *first_row,
        "layout space separates the border"
    );
}
