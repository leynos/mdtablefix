//! Corpus test: the expected fixtures are tables of the canonical model.
//!
//! Each expected fixture is a document the formatter is meant to produce, so
//! its tables are real witnesses for the model rather than inputs invented to
//! suit it. Two claims are checked over the whole corpus:
//!
//! - every contiguous run of pipe-prefixed lines is a table [`canonical_parse`] accepts, and the
//!   parsed table survives the round trip `parse(render(t)) == t`; and
//! - a named subset of those runs is byte-for-byte a [`canonical_render`] output, including the
//!   escaped-pipe and wide-character witnesses this change adds.
//!
//! The second claim is deliberately narrower than the first. Some fixtures are
//! historical formatter expectations whose padding is wider than the model
//! chooses; padding is layout, so they are still canonical tables, but they are
//! not the model's exact rendering. Requiring the named witnesses to be exact
//! keeps the corpus from passing while the escape or width rule quietly drifts.

use std::{
    fs,
    path::{Path, PathBuf},
};

use mdtablefix::table::canonical::{canonical_parse, canonical_render};

/// Fixtures that must contain at least one exact canonical rendering.
///
/// The escaped-pipe and wide-character witnesses are named explicitly so that
/// renaming, emptying or de-canonicalising one fails the corpus rather than
/// quietly reducing it.
const REQUIRED_EXACT: &[&str] = &[
    "canonical_cjk_width_expected.txt",
    "canonical_escaped_pipes_expected.txt",
];

/// Directory holding the fixture corpus.
fn fixture_dir() -> PathBuf { Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data") }

/// Expected fixtures, in a stable order.
fn expected_fixtures() -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(fixture_dir())
        .expect("the fixture directory is readable")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with("_expected.txt"))
        })
        .collect();
    paths.sort();
    paths
}

/// Splits a document into contiguous runs of pipe-prefixed lines.
fn table_runs(text: &str) -> Vec<Vec<String>> {
    let mut runs = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for line in text.lines() {
        if line.starts_with('|') {
            current.push(line.to_string());
        } else if !current.is_empty() {
            runs.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        runs.push(current);
    }
    runs
}

/// One table run, paired with the fixture that holds it.
struct FixtureTable {
    /// File name of the fixture the run came from.
    fixture: String,
    /// The run's lines, unchanged.
    lines: Vec<String>,
}

/// Every table run in the expected-fixture corpus.
fn fixture_tables() -> Vec<FixtureTable> {
    let mut tables = Vec::new();
    for path in expected_fixtures() {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        let text =
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        for lines in table_runs(&text) {
            tables.push(FixtureTable {
                fixture: name.clone(),
                lines,
            });
        }
    }
    tables
}

#[test]
fn every_fixture_table_parses_and_round_trips() {
    let tables = fixture_tables();
    let mut parsed_tables = 0_usize;

    for table in &tables {
        let parsed = canonical_parse(&table.lines).unwrap_or_else(|| {
            panic!(
                "{}: table starting {:?} is not a canonical table: {:#?}",
                table.fixture, table.lines[0], table.lines
            )
        });
        assert_eq!(
            canonical_parse(&canonical_render(&parsed)),
            Some(parsed),
            "{}: the round trip fails on a fixture table",
            table.fixture
        );
        parsed_tables += 1;
    }

    assert!(
        parsed_tables >= 9,
        "expected at least nine fixture tables, found {parsed_tables}"
    );
}

#[test]
fn named_witnesses_are_exact_canonical_renderings() {
    let tables = fixture_tables();
    let mut exact_fixtures: Vec<String> = Vec::new();

    for table in &tables {
        let parsed = canonical_parse(&table.lines)
            .unwrap_or_else(|| panic!("{}: fixture table does not parse", table.fixture));
        if canonical_render(&parsed) == table.lines {
            exact_fixtures.push(table.fixture.clone());
        }
    }
    exact_fixtures.sort();
    exact_fixtures.dedup();

    for required in REQUIRED_EXACT {
        assert!(
            exact_fixtures.iter().any(|fixture| fixture == required),
            "fixture {required} is missing or is not an exact canonical rendering; exact fixtures \
             were {exact_fixtures:?}"
        );
    }
    assert!(
        exact_fixtures.len() >= REQUIRED_EXACT.len(),
        "expected at least {} exact fixtures, found {exact_fixtures:?}",
        REQUIRED_EXACT.len()
    );
}
