//! Exercise delimiter selection and padding in canonical repair, whose
//! verified contract guarantees well-formedness alone. These cases also
//! distinguish invalid delimiter cells from valid alignment markers.

use super::{Align, canonical_parse, canonical_repair, rstest, table};

#[test]
fn widest_delimiter_pads_every_content_row() {
    let raw = ["| H |", "| :- | -: | :-: |", "| A | B |"].map(String::from);
    assert_eq!(
        canonical_repair(&raw),
        table(
            &[&["H", "", ""], &["A", "B", ""]],
            &[Align::Left, Align::Right, Align::Center],
        ),
        "the delimiter sets the column count even when every content row is shorter"
    );
}

#[test]
fn only_first_delimiter_selects_alignment() {
    let raw = ["| H |", "| :- |", "| -: |"].map(String::from);
    assert_eq!(
        canonical_repair(&raw),
        table(&[&["H"], &["-:"]], &[Align::Left]),
        "later delimiter-like rows remain payload"
    );
}

#[rstest]
#[case(":")]
#[case("")]
#[case("::")]
fn delimiter_requires_a_hyphen(#[case] marker: &str) {
    let raw = ["| A | B |".to_owned(), format!("| --- | {marker} |")];
    assert_eq!(canonical_parse(&raw), None, "invalid delimiter {marker:?}");
}
