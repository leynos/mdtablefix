//! Tests for the canonical table render/parse round trip.
//! Witnesses cover escaped pipes, Unicode widths, alignments, and repair.

use proptest::prelude::*;
use rstest::rstest;

use super::{
    Align,
    Table,
    canonical_parse,
    canonical_render,
    canonical_repair,
    display_width,
    text::{emitted_width, trim_spaces},
};

/// Builds a table from rows and a shared alignment vector.
fn table(rows: &[&[&str]], align: &[Align]) -> Table {
    Table {
        rows: rows
            .iter()
            .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
            .collect(),
        align: align.to_vec(),
    }
}

#[test]
fn render_writes_header_delimiter_and_body() {
    let rendered = canonical_render(&table(
        &[&["Name", "Value"], &["alpha", "1"]],
        &[Align::None, Align::None],
    ));
    assert_eq!(
        rendered,
        vec![
            "| Name  | Value |".to_string(),
            "| ----- | ----- |".to_string(),
            "| alpha | 1     |".to_string(),
        ],
        "header and body must share widths"
    );
}

#[test]
fn render_escapes_literal_pipes_and_widens_for_the_escape() {
    let rendered = canonical_render(&table(&[&["A"], &["x | y"]], &[Align::None]));
    assert_eq!(
        rendered,
        vec![
            "| A      |".to_string(),
            "| ------ |".to_string(),
            "| x \\| y |".to_string(),
        ],
        "escaping must widen the header and delimiter"
    );
    assert_eq!(emitted_width("x | y"), 6, "count the emitted backslash");
}

#[test]
fn width_uses_complete_emitted_payloads() {
    let witness = table(
        &[&["漢漢", r"\|"], &["a", "لالا"]],
        &[Align::None, Align::Center],
    );
    let lines = canonical_render(&witness);
    assert_eq!(
        lines[1], "| ---- | :-: |",
        "measure CJK and ligatures as whole strings"
    );
    assert_eq!(
        canonical_parse(&lines),
        Some(witness),
        "preserve the mixed-width witness"
    );
    assert_ne!(
        display_width("لا"),
        display_width("ل") + display_width("ا"),
        "lam-alef is a non-additive sequence"
    );
}

#[test]
fn render_pads_by_display_width_not_bytes_or_characters() {
    assert_eq!(display_width("漢"), 2, "CJK occupies two columns");
    assert_ne!(
        display_width("漢"),
        "漢".len(),
        "byte count overestimates width"
    );
    assert_ne!(
        display_width("漢"),
        "漢".chars().count(),
        "scalar count underestimates width"
    );

    let rendered = canonical_render(&table(&[&["漢", "x"]], &[Align::None, Align::None]));
    assert_eq!(
        rendered,
        vec!["| 漢  | x   |".to_string(), "| --- | --- |".to_string(),],
        "pad only to the separator minimum"
    );
}

#[rstest]
#[case(Align::None, "---")]
#[case(Align::Left, ":--")]
#[case(Align::Right, "--:")]
#[case(Align::Center, ":-:")]
fn render_writes_each_alignment_spelling(#[case] alignment: Align, #[case] cell: &str) {
    let rendered = canonical_render(&table(&[&["a"]], &[alignment]));
    let production = crate::table::format_separator_cells(&[1], &[cell.to_owned()]);
    assert_eq!(production, [cell], "production minimum for {alignment:?}");
    assert_eq!(
        rendered[1],
        format!("| {cell} |"),
        "marker for {alignment:?}"
    );
}

#[test]
fn parse_reads_back_the_rendered_table() {
    let original = table(
        &[&["Name", "Value"], &["a | b", "漢"]],
        &[Align::Left, Align::Center],
    );
    let rendered = canonical_render(&original);
    assert_eq!(
        canonical_parse(&rendered),
        Some(original),
        "recover header, alignment and body"
    );
}

#[test]
fn parse_ignores_padding() {
    let lines = vec![
        "|  A   | B |".to_string(),
        "| ---  | - |".to_string(),
        "|  x   | y |".to_string(),
    ];
    let parsed = canonical_parse(&lines).expect("the lines are a canonical table");
    assert_eq!(
        parsed.rows[0],
        vec!["A".to_string(), "B".to_string()],
        "strip header padding"
    );
    assert_eq!(
        parsed.rows[1],
        vec!["x".to_string(), "y".to_string()],
        "strip body padding"
    );
}

#[rstest]
#[case("A\nB", "AB")]
#[case("A\rB", "AB")]
#[case("A\r\nB", "AB")]
fn only_repair_removes_embedded_breaks(#[case] raw: &str, #[case] clean: &str) {
    let lines = [raw.to_owned(), "---".to_owned()];
    assert_eq!(
        canonical_parse(&lines),
        None,
        "reject embedded breaks in {raw:?}"
    );
    assert_eq!(
        canonical_repair(&lines),
        table(&[&[clean]], &[Align::None]),
        "repair must remove breaks from {raw:?}"
    );
}

#[test]
fn long_payload_keeps_control_characters_and_pipe_boundaries() {
    let payload = "\u{1d}\\|\u{1f}".repeat(8192);
    let original = table(&[&[&payload, ""]], &[Align::Left, Align::Right]);
    assert_eq!(
        canonical_parse(&canonical_render(&original)),
        Some(original),
        "preserve both former sentinels in long cells"
    );
}

#[test]
fn parse_rejects_a_ragged_table() {
    let lines = vec![
        "| A | B |".to_string(),
        "| - | - |".to_string(),
        "| 1 |".to_string(),
    ];
    assert_eq!(canonical_parse(&lines), None, "reject ragged bodies");
}

#[test]
fn parse_rejects_a_non_delimiter_second_row() {
    let lines = vec![
        "| A | B |".to_string(),
        "| 1 | 2 |".to_string(),
        "| 3 | 4 |".to_string(),
    ];
    assert_eq!(
        canonical_parse(&lines),
        None,
        "require a delimiter at index one"
    );
}

#[test]
fn trailing_escaped_pipe_uses_the_same_rule_as_an_interior_pipe() {
    let lines = [r"a\\|".to_owned(), "---".to_owned()];
    assert_eq!(
        canonical_parse(&lines),
        Some(table(&[&[r"a\|"]], &[Align::None])),
        "the last backslash escapes the trailing pipe"
    );
}

#[test]
fn parse_round_trips_backslashes_and_pipes() {
    for payload in ["a\\|b", "\\\\|", "\\", "|", "\\|\\|"] {
        let original = table(&[&["head"], &[payload]], &[Align::None]);
        let rendered = canonical_render(&original);
        assert_eq!(
            canonical_parse(&rendered),
            Some(original),
            "payload {payload:?} rendered as {rendered:?}"
        );
    }
}

#[test]
fn parse_rejects_fewer_than_two_lines() {
    assert_eq!(canonical_parse(&[]), None, "require a header");
    assert_eq!(
        canonical_parse(&["| A |".to_string()]),
        None,
        "require a delimiter"
    );
}

#[test]
fn repair_trims_pads_and_takes_the_delimiter_row() {
    let lines = vec![
        "  Name | Value  ".to_string(),
        " --- | ---: ".to_string(),
        " alpha | 1 ".to_string(),
        " lone ".to_string(),
    ];
    let repaired = canonical_repair(&lines);
    assert_eq!(
        repaired.align,
        vec![Align::None, Align::Right],
        "retain recovered alignment"
    );
    assert_eq!(
        repaired.rows,
        vec![
            vec!["Name".to_string(), "Value".to_string()],
            vec!["alpha".to_string(), "1".to_string()],
            vec!["lone".to_string(), String::new()],
        ],
        "pad the short row and remove the delimiter"
    );
    let rendered = canonical_render(&repaired);
    assert_eq!(
        canonical_parse(&rendered),
        Some(repaired),
        "repaired rows must survive rendering"
    );
}

#[test]
fn repair_drops_empty_rows_and_line_breaks() {
    let lines = vec![
        "| A | B |".to_string(),
        "| --- | --- |".to_string(),
        "|  |  |".to_string(),
        "| 1\r\n | 2 |".to_string(),
    ];
    let repaired = canonical_repair(&lines);
    assert_eq!(repaired.rows.len(), 2, "discard the empty row");
    assert_eq!(
        repaired.rows[1],
        vec!["1".to_string(), "2".to_string()],
        "remove breaks before padding"
    );
}

#[test]
fn repair_of_empty_input_is_well_formed() {
    let repaired = canonical_repair(&[]);
    assert_eq!(
        repaired.rows,
        vec![vec![String::new()]],
        "synthesize one empty cell"
    );
    assert_eq!(
        repaired.align,
        vec![Align::None],
        "default to unspecified alignment"
    );
    let rendered = canonical_render(&repaired);
    assert_eq!(
        canonical_parse(&rendered),
        Some(repaired),
        "the fallback table must round-trip"
    );
}

/// Draw any scalar except CR and LF, then normalize ASCII edge spaces.
fn payload_strategy() -> impl Strategy<Value = String> + Clone {
    proptest::collection::vec(any::<char>(), 0..5).prop_map(|chars| {
        let text: String = chars
            .into_iter()
            .filter(|character| *character != '\n' && *character != '\r')
            .collect();
        trim_spaces(&text)
    })
}

/// An alignment strategy covering all four spellings.
fn align_strategy() -> impl Strategy<Value = Align> {
    prop_oneof![
        Just(Align::None),
        Just(Align::Left),
        Just(Align::Right),
        Just(Align::Center),
    ]
}

/// A strategy for canonical tables of one to three columns and rows, drawing
/// payloads from `payloads`.
fn canonical_table(
    payloads: impl Strategy<Value = String> + Clone,
) -> impl Strategy<Value = Table> {
    (1..4usize).prop_flat_map(move |columns| {
        let payloads = payloads.clone();
        let rows =
            proptest::collection::vec(proptest::collection::vec(payloads, columns..=columns), 1..4);
        let align = proptest::collection::vec(align_strategy(), columns..=columns);
        (rows, align).prop_map(|(rows, align)| Table { rows, align })
    })
}

/// A payload strategy over characters whose display width is unambiguous.
///
/// The width property below compares whole rendered lines, which is only
/// additive for text `unicode-width` measures character by character. The
/// round-trip property above is not restricted this way.
fn narrow_payload_strategy() -> impl Strategy<Value = String> + Clone {
    proptest::collection::vec(
        prop_oneof![Just('a'), Just(' '), Just('|'), Just('\\'), Just('漢')],
        0..5,
    )
    .prop_map(|chars| trim_spaces(chars.into_iter().collect::<String>().as_str()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn canonical_parse_of_canonical_render_is_the_original(
        table in canonical_table(payload_strategy())
    ) {
        let rendered = canonical_render(&table);
        prop_assert_eq!(canonical_parse(&rendered), Some(table), "preserve canonical payloads and alignments");
    }

    #[test]
    fn delimiter_widths_match_the_widest_escaped_payloads(
        table in canonical_table(payload_strategy())
    ) {
        let lines = canonical_render(&table);
        let markers: Vec<_> = lines[1].trim_matches('|').split('|').collect();
        prop_assert_eq!(markers.len(), table.align.len(), "emit one marker per column");
        for (column, marker) in markers.iter().enumerate() {
            let expected = table.rows.iter()
                .map(|row| display_width(&row[column].replace('|', r"\|")))
                .fold(3, usize::max);
            prop_assert_eq!(marker.trim().chars().count(), expected, "wrong escaped maximum at column {}", column);
        }
    }

    #[test]
    fn rendered_rows_are_rectangular(table in canonical_table(narrow_payload_strategy())) {
        let rendered = canonical_render(&table);
        let widths: Vec<usize> = rendered.iter().map(|line| display_width(line)).collect();
        // Every line of the rendering occupies the same number of columns, so
        // alignment holds on the emitted text and not merely on the payloads.
        prop_assert!(widths.iter().all(|width| *width == widths[1]), "narrow rows must share the same width");
    }
}

#[path = "tests/recovery.rs"]
mod recovery;
