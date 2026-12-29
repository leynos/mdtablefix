//! Public conversion's footnote replay is checked against fixtures and a counterexample.

use mdtablefix::convert_footnotes;
use rstest::rstest;

#[rstest]
#[case(
    "data/cli-matrix/footnotes.dat",
    include_str!("data/cli-matrix/footnotes.dat")
)]
#[case(
    "data/fences_footnotes_expected.txt",
    include_str!("data/fences_footnotes_expected.txt")
)]
#[case(
    "data/fences_footnotes_input.txt",
    include_str!("data/fences_footnotes_input.txt")
)]
#[case(
    "data/footnotes_definition_first_input.txt",
    include_str!("data/footnotes_definition_first_input.txt")
)]
#[case(
    "data/footnotes_expected.txt",
    include_str!("data/footnotes_expected.txt")
)]
#[case(
    "data/footnotes_fence_toggle_expected.txt",
    include_str!("data/footnotes_fence_toggle_expected.txt")
)]
#[case(
    "data/footnotes_fence_toggle_input.txt",
    include_str!("data/footnotes_fence_toggle_input.txt")
)]
#[case(
    "data/footnotes_input.txt",
    include_str!("data/footnotes_input.txt")
)]
#[case(
    "data/footnotes_regression_expected.txt",
    include_str!("data/footnotes_regression_expected.txt")
)]
#[case(
    "data/footnotes_regression_input.txt",
    include_str!("data/footnotes_regression_input.txt")
)]
#[case(
    "data/footnotes_wrap_expected.txt",
    include_str!("data/footnotes_wrap_expected.txt")
)]
#[case(
    "data/idempotence/issue_484_footnotes_wrap.dat",
    include_str!("data/idempotence/issue_484_footnotes_wrap.dat")
)]
fn fixture_replay_is_byte_stable_on_pass_two(#[case] fixture: &str, #[case] input: &str) {
    let rows = input.lines().map(String::from).collect::<Vec<_>>();
    let once = convert_footnotes(&rows);
    let twice = convert_footnotes(&once);
    let keeps_final_newline = input.ends_with('\n');
    let once_bytes = render_bytes(&once, keeps_final_newline);
    let twice_bytes = render_bytes(&twice, keeps_final_newline);
    assert_eq!(
        twice_bytes, once_bytes,
        "footnote fixture {fixture} must have byte-identical output after pass two",
    );
}

fn render_bytes(rows: &[String], keeps_final_newline: bool) -> Vec<u8> {
    let mut bytes = rows.join("\n").into_bytes();
    if keeps_final_newline {
        bytes.push(b'\n');
    }
    bytes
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

#[test]
fn continuation_references_retain_their_targets_across_passes() {
    let input = concat!(
        "Text [^9].\n",
        "\n",
        "[^3]: third\n",
        "    See [^8].\n",
        "[^9]: ninth\n",
        "    See [^7].\n",
        "[^8]: eighth\n",
        "[^7]: seventh\n",
    );
    let rows = input.lines().map(String::from).collect::<Vec<_>>();
    let once = convert_footnotes(&rows);
    let twice = convert_footnotes(&once);

    for pass in [&once, &twice] {
        for (owner, target) in [("third", "eighth"), ("ninth", "seventh")] {
            let reference = pass.windows(2).find_map(|pair| match pair {
                [header, line] if header.ends_with(owner) => line
                    .trim()
                    .strip_prefix("See ")
                    .and_then(|text| text.strip_suffix('.')),
                _ => None,
            });
            assert!(
                reference.is_some_and(|label| pass.contains(&format!("{label}: {target}"))),
                "the continuation of {owner} must still refer to {target} in {pass:?}",
            );
        }
    }
}

#[rstest]
#[case::bare("```rust\nnote.7\n```")]
#[case::quoted("> ~~~\n> note.7\n> ~~~rust\n> note.8\n> ~~~")]
#[case::continuation("```\n    note.7\n    note.8\n```")]
fn fenced_bare_references_are_preserved(#[case] block: &str) {
    let source = block.lines().map(String::from).collect::<Vec<_>>();
    assert_eq!(
        convert_footnotes(&source),
        source,
        "public conversion must preserve fenced text in {block:?}"
    );
    let mut with_prose = source.clone();
    with_prose.push("note.7".to_owned());
    let mut expected = source;
    expected.push("note.[^1]".to_owned());
    assert_eq!(
        convert_footnotes(&with_prose),
        expected,
        "prose after the closing marker must still convert and renumber"
    );
}
