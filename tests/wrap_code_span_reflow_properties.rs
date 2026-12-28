//! Property tests for cross-line inline-code wrapping stability.

use mdtablefix::wrap::wrap_text;
use proptest::prelude::*;
use unicode_width::UnicodeWidthStr;

#[rstest::rstest]
#[case("", "")]
#[case(" `0.1^YYYYMMDDgit<short>`", "\n  Date/Author: 2026-09-21, Claude.")]
fn prefixed_rpm_example_keeps_touching_commands(#[case] version: &str, #[case] tail: &str) {
    let input = format!(
        concat!(
            "- Decision: snapshot versioning{} with `Release:\n",
            "  N%{{?dist}}`, no epoch. Upstream declares version `0.1` in `meson.build` but\n",
            "  has no tags. RPM's caret sorts a snapshot after `0.1` and before `0.1.1`\n",
            "  or `0.2`; ordering is demonstrated with `rpmdev-vercmp`/`rpm --eval\n",
            "  '%{{lua:…rpm.vercmp…}}'` in a test.{}"
        ),
        version, tail
    );
    let lines = input.lines().map(str::to_owned).collect::<Vec<_>>();
    let once = wrap_text(&lines, 80);
    let joined = "`rpmdev-vercmp`/`rpm --eval '%{lua:…rpm.vercmp…}'`";
    assert!(
        once.iter().any(|line| line.contains(joined)),
        "keep both commands intact: {once:?}"
    );
    assert_eq!(
        wrap_text(&once, 80),
        once,
        "the second pass must preserve the layout"
    );
}

proptest! {
    #[test]
    fn touching_commands_survive_a_deferred_opener(
        word in "[a-z]{2,10}",
        separator in prop_oneof![Just("/"), Just("界"), Just("-")],
        width in 40usize..=80,
    ) {
        let input = vec![
            "- Start `a".to_owned(),
            "  b` and then".to_owned(),
            format!("  try `{word}`{separator}`run"),
            "  now` for details.".to_owned(),
        ];
        let run = format!("`{word}`{separator}`run now`");
        let once = wrap_text(&input, width);
        prop_assert!(once.iter().any(|line| line.contains(&run)));
        prop_assert_eq!(wrap_text(&once, width), once);
    }

    #[test]
    fn prefixed_cross_line_code_span_with_tail_reaches_a_fixed_point(
        before in "[a-z]{4,16}( [a-z]{4,16}){1,3}",
        code_first in "[a-z]{8,24}",
        code_second in "[a-z]{8,24}",
        tail in "[a-z]{4,12}( [a-z]{4,12}){4,10}",
        width in 48usize..=80,
    ) {
        let input = vec![
            format!("- {before} `{code_first}"),
            format!("  {code_second}` {tail}"),
            "  concluding words extend the same list item.".to_string(),
        ];

        let joined_span = format!("`{code_first} {code_second}`");
        prop_assume!(UnicodeWidthStr::width(joined_span.as_str()) <= width - 2);

        let once = wrap_text(&input, width);
        prop_assert!(once.iter().any(|line| line.contains(&joined_span)));
        for word in tail.split_whitespace() {
            prop_assert!(
                once.iter()
                    .any(|line| line.split_whitespace().any(|actual| actual == word))
            );
        }
        prop_assert_eq!(wrap_text(&once, width), once);
    }

    #[test]
    fn conforming_cross_line_code_span_never_becomes_overlong(
        first in "[a-z]{20,36}",
        second in "[a-z]{20,36}",
        third in "[a-z]{20,36}",
        width in 48usize..=64,
    ) {
        let joined_span = format!("`{first} {second} {third}`");
        let input = vec![
            "Introductory prose:".to_string(),
            format!("`{first}"),
            second,
            format!("{third}`"),
        ];
        prop_assume!(input.iter().all(|line| UnicodeWidthStr::width(line.as_str()) <= width));
        prop_assume!(UnicodeWidthStr::width(joined_span.as_str()) > width);

        let output = wrap_text(&input, width);

        prop_assert_eq!(&output, &input);
        prop_assert!(output.iter().all(|line| UnicodeWidthStr::width(line.as_str()) <= width));
    }
}
