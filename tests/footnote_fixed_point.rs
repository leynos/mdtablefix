//! Public conversion must settle numeric labels and definition blocks in one pass.

use mdtablefix::convert_footnotes;
use rstest::rstest;

#[rstest]
#[case(include_str!("data/fences_footnotes_expected.txt"))]
#[case(include_str!("data/fences_footnotes_input.txt"))]
#[case(include_str!("data/footnotes_definition_first_input.txt"))]
#[case(include_str!("data/footnotes_expected.txt"))]
#[case(include_str!("data/footnotes_fence_toggle_expected.txt"))]
#[case(include_str!("data/footnotes_fence_toggle_input.txt"))]
#[case(include_str!("data/footnotes_input.txt"))]
#[case(include_str!("data/footnotes_regression_expected.txt"))]
#[case(include_str!("data/footnotes_regression_input.txt"))]
#[case(include_str!("data/footnotes_wrap_expected.txt"))]
fn conversion_settles_on_first_pass(#[case] input: &str) {
    let rows = input.lines().map(String::from).collect::<Vec<_>>();
    let once = convert_footnotes(&rows);
    let twice = convert_footnotes(&once);
    assert_eq!(twice, once, "conversion changed the settled rows");
}

#[test]
fn references_take_priority_over_an_earlier_definition() {
    let rows = include_str!("data/footnotes_definition_first_input.txt")
        .lines()
        .map(String::from)
        .collect::<Vec<_>>();
    assert_eq!(
        convert_footnotes(&rows),
        [
            "[^2]: Earlier definition.",
            "",
            "Later reference[^1] and then[^2]."
        ],
        "physical definition order must not reserve a reference rank",
    );
}

#[test]
fn continuation_lines_move_with_their_definition() {
    let rows = [
        "Text [^9] and [^3].",
        "",
        "[^3]: third",
        "    continuation one",
        "    continuation two",
        "[^9]: ninth",
    ]
    .map(String::from);
    assert_eq!(
        convert_footnotes(&rows),
        [
            "Text [^1] and [^2].",
            "",
            "[^1]: ninth",
            "[^2]: third",
            "    continuation one",
            "    continuation two",
        ],
        "mapped order must preserve both continuation lines",
    );
}
