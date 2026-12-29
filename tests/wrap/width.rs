//! Whole-document width regressions for a resumed, tightly joined code span.

use mdtablefix::{process::WRAP_COLS, process_stream, wrap::wrap_text};
use unicode_width::UnicodeWidthStr;

#[test]
fn tight_emoji_seam_fits_the_prefixed_document_exactly() {
    let prefix = format!("- {} `", "a".repeat(WRAP_COLS - 7));
    let input = vec![prefix.clone(), "  👩‍".to_owned(), "  💻`".to_owned()];
    let expected = format!("{prefix}👩‍💻`");
    assert_eq!(
        expected.width(),
        WRAP_COLS,
        "the joined line must fit exactly"
    );
    let output = process_stream(&input);
    assert_eq!(
        output,
        [expected],
        "the closing chunk must preserve the emoji"
    );
    assert_eq!(
        process_stream(&output),
        output,
        "document reflow must be stable"
    );
}

#[test]
fn narrow_prefixed_code_keeps_the_unbreakable_atom_intact() {
    let source = vec!["- `界👩‍💻`".to_owned()];
    for width in [0, 1, 2, usize::MAX] {
        assert_eq!(
            wrap_text(&source, width),
            source,
            "a prefix cannot create a break inside the code at width {width}"
        );
    }
}

/// Separate named cases let a heap profiler measure the same public path
/// at two scales without including compilation in the sample.
#[rstest::rstest]
#[case::short_prose(128, false)]
#[case::long_prose(2048, false)]
#[case::short_span(128, true)]
#[case::long_span(2048, true)]
fn growing_paragraph(#[case] count: usize, #[case] pending: bool) {
    let (source, expected) = if pending {
        let mut lines = vec!["- `".to_owned()];
        lines.extend(std::iter::repeat_n("  界".to_owned(), count));
        lines.push("  `".to_owned());
        (lines, format!("- `{}`", "界".repeat(count)))
    } else {
        let text = vec!["hello"; count].join(" ");
        (vec![text.clone()], text)
    };
    let output = wrap_text(&source, usize::MAX);
    assert_eq!(output, [expected], "the whole paragraph must fit intact");
}
