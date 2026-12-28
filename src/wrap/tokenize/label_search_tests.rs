//! Label boundary reuse, measured in bytes of disjoint searches per line.

use proptest::prelude::*;
use rstest::rstest;

use super::{LabelCursor, LabelSearches, parse_link_or_image_cached, parse_link_text};
use crate::wrap::tokenize::segment_inline;

#[rstest]
#[case::link("[", r"å\]", &["[", r"å\]"])]
#[case::image("![", r"å\]", &["!", "[", r"å\]"])]
#[case::footnote("[^", r"å\]", &["[", r"^å\]"])]
#[case::failed_reference("[", "][tail", &["[", "]", "[", "tail"])]
fn malformed_labels_share_search_work(
    #[case] opener: &str,
    #[case] tail: &str,
    #[case] final_tokens: &[&str],
) {
    for count in [16, 64, 256] {
        let prefix = opener.repeat(count);
        let text = format!("{prefix}{tail}");
        let mut labels = LabelSearches::default();
        for (start, ch) in prefix
            .char_indices()
            .filter(|(_, ch)| matches!(ch, '[' | '!'))
        {
            let actual = parse_link_or_image_cached(&text, start, &mut None, &mut labels);
            assert_eq!(
                actual,
                (ch.to_string(), start + ch.len_utf8()),
                "malformed label at {start} should consume one character",
            );
        }
        let scanned = labels.primary.scanned_bytes + labels.reference.scanned_bytes;
        assert_eq!(
            scanned,
            text.len() - usize::from(opener.starts_with('!')),
            "the first primary and reference scans should serve every prefix opener",
        );
        let tokens = segment_inline(&text);
        assert_eq!(tokens.concat(), text, "fallback should preserve every byte");
        // Each earlier opener falls back one character at a time. At the final
        // opener, a closing bracket is punctuation and a fresh opening bracket
        // starts its own candidate, even when the reference never closes.
        let mut expected = opener
            .repeat(count - 1)
            .chars()
            .map(|ch| ch.to_string())
            .collect::<Vec<_>>();
        expected.extend(final_tokens.iter().copied().map(str::to_owned));
        assert_eq!(
            tokens, expected,
            "unexpected fallback grouping for {text:?}"
        );
    }
}

#[test]
fn label_cursors_and_code_search_share_a_line_without_consuming_each_other() {
    let source = "``[hidden]`` [x](a) [^n] `[also hidden]` [a][b] [[oops";
    assert_eq!(
        segment_inline(source),
        [
            "``[hidden]``",
            " ",
            "[x](a)",
            " ",
            "[^n]",
            " ",
            "`[also hidden]`",
            " ",
            "[a][b]",
            " ",
            "[",
            "[",
            "oops",
        ],
        "code must hide its brackets and later labels must still parse or fall back"
    );
}

proptest! {
    #[test]
    fn shared_search_matches_fresh_search(
        chars in prop::collection::vec(
            prop_oneof![Just('['), Just(']'), Just('\\'), any::<char>()],
            0..128,
        ),
    ) {
        let text: String = chars.into_iter().collect();
        let mut cursor = LabelCursor::default();
        for (start, _) in text.match_indices('[') {
            prop_assert_eq!(cursor.find(&text, start), parse_link_text(&text, start));
        }
        prop_assert!(cursor.scanned_bytes <= text.len());
    }
}
