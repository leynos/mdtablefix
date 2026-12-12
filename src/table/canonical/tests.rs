//! Tests for the canonical table render/parse round trip.
//!
//! The examples here are the witnesses the issue names: a literal pipe in a
//! payload, a wide CJK character, every alignment spelling, and a repair of
//! malformed input. The property tests generate canonical tables from the full
//! `char` range, excluding only the two line-break characters the model
//! excludes, so the round trip is exercised beyond the hand-written cases.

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
        ]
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
        ]
    );
    assert_eq!(emitted_width("x | y"), 6);
}

#[test]
fn render_pads_by_display_width_not_bytes_or_characters() {
    // "漢" is three bytes, one character, and two terminal columns. Only the
    // column count makes the row line up, which is why the width measure is
    // part of the statement rather than an implementation detail.
    assert_eq!(display_width("漢"), 2);
    assert_ne!(display_width("漢"), "漢".len());
    assert_ne!(display_width("漢"), "漢".chars().count());

    let rendered = canonical_render(&table(&[&["漢", "x"]], &[Align::None, Align::None]));
    assert_eq!(
        rendered,
        vec!["| 漢  | x   |".to_string(), "| --- | --- |".to_string(),]
    );
}

#[rstest]
#[case(Align::None, "---")]
#[case(Align::Left, ":--")]
#[case(Align::Right, "--:")]
#[case(Align::Center, ":-:")]
fn render_writes_each_alignment_spelling(#[case] alignment: Align, #[case] cell: &str) {
    let rendered = canonical_render(&table(&[&["a"]], &[alignment]));
    assert_eq!(rendered[1], format!("| {cell} |"));
}

#[test]
fn parse_reads_back_the_rendered_table() {
    let original = table(
        &[&["Name", "Value"], &["a | b", "漢"]],
        &[Align::Left, Align::Center],
    );
    let rendered = canonical_render(&original);
    assert_eq!(canonical_parse(&rendered), Some(original));
}

#[test]
fn parse_ignores_padding() {
    let lines = vec![
        "|  A   | B |".to_string(),
        "| ---  | - |".to_string(),
        "|  x   | y |".to_string(),
    ];
    let parsed = canonical_parse(&lines).expect("the lines are a canonical table");
    assert_eq!(parsed.rows[0], vec!["A".to_string(), "B".to_string()]);
    assert_eq!(parsed.rows[1], vec!["x".to_string(), "y".to_string()]);
}

#[test]
fn parse_rejects_a_ragged_table() {
    let lines = vec![
        "| A | B |".to_string(),
        "| - | - |".to_string(),
        "| 1 |".to_string(),
    ];
    assert_eq!(canonical_parse(&lines), None);
}

#[test]
fn parse_rejects_a_non_delimiter_second_row() {
    let lines = vec![
        "| A | B |".to_string(),
        "| 1 | 2 |".to_string(),
        "| 3 | 4 |".to_string(),
    ];
    assert_eq!(canonical_parse(&lines), None);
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
    assert_eq!(canonical_parse(&[]), None);
    assert_eq!(canonical_parse(&["| A |".to_string()]), None);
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
    assert_eq!(repaired.align, vec![Align::None, Align::Right]);
    assert_eq!(
        repaired.rows,
        vec![
            vec!["Name".to_string(), "Value".to_string()],
            vec!["alpha".to_string(), "1".to_string()],
            vec!["lone".to_string(), String::new()],
        ]
    );
    let rendered = canonical_render(&repaired);
    assert_eq!(canonical_parse(&rendered), Some(repaired));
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
    assert_eq!(repaired.rows.len(), 2);
    assert_eq!(repaired.rows[1], vec!["1".to_string(), "2".to_string()]);
}

#[test]
fn repair_of_empty_input_is_well_formed() {
    let repaired = canonical_repair(&[]);
    assert_eq!(repaired.rows, vec![vec![String::new()]]);
    assert_eq!(repaired.align, vec![Align::None]);
    let rendered = canonical_render(&repaired);
    assert_eq!(canonical_parse(&rendered), Some(repaired));
}

/// A payload strategy over the full `char` range, excluding only the two
/// line-break characters the model excludes.
///
/// The generated text is then trimmed of ASCII spaces, because a payload with
/// leading or trailing spaces is outside the canonical model by definition
/// rather than a failing case of the theorem.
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
        prop_assert_eq!(canonical_parse(&rendered), Some(table));
    }

    #[test]
    fn rendered_rows_are_rectangular(table in canonical_table(narrow_payload_strategy())) {
        let rendered = canonical_render(&table);
        let widths: Vec<usize> = rendered.iter().map(|line| display_width(line)).collect();
        // Every line of the rendering occupies the same number of columns, so
        // alignment holds on the emitted text and not merely on the payloads.
        prop_assert!(widths.iter().all(|width| *width == widths[1]));
    }
}
