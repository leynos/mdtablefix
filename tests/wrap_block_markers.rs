//! Wrapping cannot manufacture a new block marker from paragraph text.

use assert_cmd::Command;
use mdtablefix::wrap_text;
use proptest::prelude::*;
use rstest::rstest;

#[rstest]
#[case("#535")]
#[case("#686")]
#[case("#identifier")]
#[case("-")]
#[case("+")]
#[case(">")]
#[case("1.")]
fn a_continuation_does_not_expose_a_marker(#[case] marker: &str) {
    let source = format!("{} issue {marker} rest", "a".repeat(70));
    let once = wrap_text(std::slice::from_ref(&source), 76);
    assert_eq!(once.join(" "), source, "preserve the source words");
    assert!(
        once.iter()
            .any(|line| line.contains(&format!("issue {marker}"))),
        "the marker and preceding word must travel together: {once:?}"
    );
    assert_eq!(wrap_text(&once, 76), once, "the second pass must be stable");
}

#[test]
fn cli_keeps_numeric_headings_but_produces_no_new_md018_candidates() {
    let lead = "aaaa ".repeat(15);
    let source = format!("# 252\n\n{lead}`x` #686 replaced a thing.\n");
    let output = Command::cargo_bin("mdtablefix")
        .expect("locate the formatter")
        .args(["--wrap", "--renumber", "--breaks", "--ellipsis", "--fences"])
        .write_stdin(source)
        .assert()
        .success();
    let text = std::str::from_utf8(&output.get_output().stdout).expect("formatter emits UTF-8");
    let headings: Vec<_> = text.lines().filter(|line| line.starts_with('#')).collect();
    assert_eq!(
        headings,
        ["# 252"],
        "only the intentional heading may reach MD018"
    );
    assert!(
        text.contains("`x` #686"),
        "keep the reference with the code span"
    );
}

#[test]
fn overlong_pair_does_not_leave_a_paragraph_final_hash_alone() {
    let source = format!("{} #535", "a".repeat(76));
    assert_eq!(
        wrap_text(std::slice::from_ref(&source), 80),
        [source],
        "a long pair is preferable to a false heading"
    );
}

#[test]
fn literals_links_and_escaped_hashes_keep_their_source_spelling() {
    let lines = ["~~~", "#252", "~~~", r"\#252 `#252` [#252](url)"].map(str::to_owned);
    assert_eq!(
        wrap_text(&lines, 80),
        lines,
        "literal and linked references stay intact"
    );
}

proptest! {
    #[test]
    fn references_survive_width_boundaries(
        word in "[a-zé界]{1,14}",
        id in "[A-Za-z0-9é界]{1,14}",
        width in 5usize..50,
        trailing in any::<bool>(),
    ) {
        let pair = format!("{word} #{id}");
        let tail = if trailing { " rest" } else { "" };
        let source = format!("see {pair}{tail}");
        let wrapped = wrap_text(std::slice::from_ref(&source), width);
        prop_assert_eq!(wrapped.join(" "), source);
        prop_assert!(wrapped.iter().any(|line| line.contains(&pair)));
        prop_assert_eq!(wrap_text(&wrapped, width), wrapped);
    }
}
