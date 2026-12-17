//! Check every pipe-prefixed table in expected documents against its rendering.
//! Production reflow retains the source delimiter width in the month regression.
//! Canonical tables carry only payloads and alignments, so that one column shrinks.

use camino::Utf8Path;
use cap_std::{ambient_authority, fs_utf8::Dir};
use mdtablefix::table::canonical::{canonical_parse, canonical_render};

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
        for run in lines
            .split(|line| !line.starts_with('|'))
            .filter(|run| !run.is_empty())
        {
            tables.push((name.clone(), run.to_vec()));
        }
    }
    Ok(tables)
}

#[test]
fn expected_tables_render_exactly() -> std::io::Result<()> {
    let tables = fixture_tables()?;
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
    Ok(())
}

#[test]
fn month_column_shrinks_only_by_the_source_delimiter_excess() {
    let source: Vec<_> = include_str!("data/month_seconds_expected.txt")
        .lines()
        .map(String::from)
        .collect();
    let table = canonical_parse(&source).expect("month regression is a valid table");
    let mut expanded = canonical_render(&table);
    assert_eq!(
        expanded[1], "| --------- | ---------: |",
        "September sets the nine-column maximum"
    );
    // Restore the two columns after the nine-character maximum (September).
    for (index, line) in expanded.iter_mut().enumerate() {
        line.insert_str(11, if index == 1 { "--" } else { "  " });
    }
    assert_eq!(expanded, source, "only the two source columns may differ");
}
