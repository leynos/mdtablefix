//! Check public footnote conversion against fixtures and targeted regressions.
//!
//! Fixture replay compares bytes on the covered inputs. The continuation
//! regression preserves reference targets across passes while recording a
//! known whole-document replay counterexample. These tests provide executable
//! evidence for sampled native paths, not universal idempotence.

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
    assert_ne!(
        once, rows,
        "the fixture must exercise renumbering on its first pass"
    );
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

proptest::proptest! {
    #[test]
    fn generated_definition_orders_replay_with_continuations(
        count in 1usize..20, reverse in proptest::bool::ANY,
        definition_first in proptest::bool::ANY,
    ) {
        let references = (1..=count).map(|n| format!("[^{}]", n * 3)).collect::<Vec<_>>().join(" ");
        let order: Vec<_> = if reverse { (1..=count).rev().collect() } else { (1..=count).collect() };
        let mut definitions = Vec::new();
        for &n in &order {
            definitions.push(format!("[^{}]: body {n}", n * 3));
            definitions.push("    continuation without references".to_owned());
        }
        let mut input = vec!["```".to_owned(), "note.999".to_owned(), "```".to_owned(), String::new()];
        if definition_first {
            input.extend(definitions); input.push(String::new()); input.push(references);
        } else {
            input.push(references); input.push(String::new()); input.extend(definitions);
        }
        let once = convert_footnotes(&input);
        let actual: Vec<_> = once.iter().filter(|line| line.starts_with("[^" ) && line.contains(": body")).cloned().collect();
        // Only a terminal definition block is reordered. Earlier definitions
        // keep their physical positions while their labels are rewritten.
        let expected_order: Vec<_> = if definition_first { order } else { (1..=count).collect() };
        let expected: Vec<_> = expected_order.iter().map(|n| format!("[^{n}]: body {n}")).collect();
        proptest::prop_assert_eq!(actual, expected, "definition bodies must follow settled reference ranks");
        proptest::prop_assert_eq!(convert_footnotes(&once), once,
            "generated documents without continuation references must replay");
    }

    #[test]
    fn generated_fenced_references_preserve_payload(number in 1usize..10000, tildes in proptest::bool::ANY) {
        let marker = if tildes { "~~~" } else { "```" };
        let literal = format!("note.{number}");
        let input = [marker.to_owned(), literal.clone(), marker.to_owned(), literal.clone()];
        let output = convert_footnotes(&input);
        proptest::prop_assert_eq!(output, vec![marker.to_owned(), literal, marker.to_owned(), "note.[^1]".to_owned()],
            "only prose after the closing fence should change");
    }
}

proptest::proptest! {
    #[test]
    fn generated_ties_and_unreferenced_definitions_preserve_source_order(
        unused in proptest::collection::vec(20usize..1000, 1..16),
    ) {
        let mut input = vec!["Text [^9].".to_owned(), String::new(),
            "[^9]: first duplicate".to_owned(), "[^9]: second duplicate".to_owned()];
        for (index, label) in unused.iter().enumerate() {
            input.push(format!("[^{label}]: unused-{index}"));
        }
        let output = convert_footnotes(&input);
        let bodies: Vec<_> = output.iter().filter_map(|row| row.split_once(": ").map(|(_, body)| body)).collect();
        let expected = duplicate_definition_oracle(&unused);
        let expected_refs: Vec<_> = expected.iter().map(String::as_str).collect();
        proptest::prop_assert_eq!(bodies, expected_refs,
            "settled label groups follow first occurrence, with source order inside each group");
        proptest::prop_assert_eq!(convert_footnotes(&output), output,
            "duplicate label groups without continuation references must replay");
    }
}

/// Model first occurrence ranks and stable source ordering without formatter helpers.
fn duplicate_definition_oracle(unused: &[usize]) -> Vec<String> {
    let mut order: Vec<_> = (0..unused.len()).collect();
    order.sort_by_key(|&index| {
        (
            unused.iter().position(|label| *label == unused[index]),
            index,
        )
    });
    let mut expected = vec!["first duplicate".to_owned(), "second duplicate".to_owned()];
    expected.extend(order.into_iter().map(|index| format!("unused-{index}")));
    expected
}

/// Retain the minimal generated witnesses for positional and duplicate-label contracts.
#[test]
fn minimal_ordering_witnesses_preserve_definitions_and_replay() {
    let early = [
        "[^6]: body 2",
        "    continuation",
        "[^3]: body 1",
        "    continuation",
        "",
        "Text [^3] [^6].",
    ]
    .map(String::from);
    let early_once = convert_footnotes(&early);
    assert_eq!(
        early_once,
        [
            "[^2]: body 2",
            "    continuation",
            "[^1]: body 1",
            "    continuation",
            "",
            "Text [^1] [^2]."
        ],
        "nonterminal definitions retain positions and continuation payload"
    );
    assert_eq!(
        convert_footnotes(&early_once),
        early_once,
        "nonterminal witness must replay"
    );
    let duplicates = [
        "Text [^9].",
        "",
        "[^9]: first duplicate",
        "[^9]: second duplicate",
        "[^479]: unused-0",
        "[^20]: unused-1",
        "[^479]: unused-2",
    ]
    .map(String::from);
    let once = convert_footnotes(&duplicates);
    let bodies: Vec<_> = once
        .iter()
        .filter_map(|row| row.split_once(": ").map(|(_, body)| body.to_owned()))
        .collect();
    assert_eq!(
        bodies,
        duplicate_definition_oracle(&[479, 20, 479]),
        "repeated unused labels share their first assigned rank"
    );
    assert_eq!(
        convert_footnotes(&once),
        once,
        "duplicate witness must replay"
    );
}
