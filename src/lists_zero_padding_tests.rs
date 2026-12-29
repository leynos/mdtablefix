//! Regression and property tests for positive zero-padded list markers.

use proptest::prelude::*;

use super::{
    super::{parse_numbered, renumber_lists},
    owned,
};
use crate::classify::{ClassifyCtx, LineClass, classify_line_with_body};

#[test]
fn parse_numbered_accepts_positive_markers_with_leading_zeroes() {
    assert_eq!(
        parse_numbered("0008. item"),
        Some((0, "", " ", "item")),
        "expected a positive zero-padded marker to parse",
    );
    assert_eq!(
        parse_numbered("000. item"),
        None,
        "expected an all-zero marker to remain outside renumbering",
    );
    assert_eq!(
        parse_numbered("08) item"),
        None,
        "expected parenthesis markers to remain outside renumbering",
    );
}

#[test]
fn padded_one_matches_shared_classifier_list_role() {
    let classification = classify_line_with_body("01. item", &ClassifyCtx::default()).class;

    assert_eq!(
        classification,
        LineClass::ListItem,
        "expected the shared classifier to treat padded one as an ordered list item",
    );
}

#[test]
fn shared_classifier_keeps_its_nine_digit_limit() {
    let classify = |line: &str| classify_line_with_body(line, &ClassifyCtx::default()).class;

    assert_eq!(
        classify("000000001. item"),
        LineClass::ListItem,
        "expected the classifier to accept a nine-digit ordered marker",
    );
    assert_eq!(
        classify("0000000001. item"),
        LineClass::ParagraphText,
        "expected the classifier to reject a ten-digit ordered marker",
    );
    assert!(
        parse_numbered("0000000001. item").is_some(),
        "expected the renumber scanner to retain its existing unbounded digit run",
    );
}

#[test]
fn renumbers_zero_padded_markers_as_one_sequence_across_blank_lines() {
    let input = ["08. eight", "", "09. nine", "", "10. ten", "", "11. eleven"];
    let expected = ["1. eight", "", "2. nine", "", "3. ten", "", "4. eleven"];

    assert_eq!(
        renumber_lists(&owned(&input)),
        owned(&expected),
        "expected zero-padded markers to continue across blank lines",
    );
}

#[test]
fn zero_valued_and_parenthesis_markers_remain_unchanged() {
    let input = ["0. zero", "00. still zero", "08) parenthesis"];

    assert_eq!(
        renumber_lists(&owned(&input)),
        owned(&input),
        "expected unsupported marker forms to remain unchanged",
    );
}

#[test]
fn zero_padded_one_interrupts_paragraph_text() {
    let input = ["Paragraph text", "01. first item"];
    let expected = ["Paragraph text", "1. first item"];

    assert_eq!(
        renumber_lists(&owned(&input)),
        owned(&expected),
        "expected a zero-padded one to retain list-interruption behaviour",
    );
}

#[rstest::rstest]
#[case("0002. text")]
#[case("010. text")]
#[case("0010. text")]
fn padded_non_one_cannot_interrupt_a_paragraph(#[case] line: &str) {
    let input = owned(&["Paragraph text", line]);
    assert_eq!(
        renumber_lists(&input),
        input,
        "only numeric one can interrupt a paragraph"
    );
}

proptest! {
    /// Positive padded marker runs become one unpadded sequence.
    ///
    /// The expected numbers are built from the generated item count, so
    /// the oracle does not share the production marker parser.
    #[test]
    fn positive_padded_markers_form_one_sequence_and_a_fixed_point(
        start in 8usize..=15,
        item_count in 1usize..=16,
        extra_zeroes in 0usize..=6,
        separator in prop::sample::select(vec![" ", "\t"]),
        blank_separated in any::<bool>(),
    ) {
        let last_marker = start + item_count - 1;
        let width = last_marker.to_string().len() + extra_zeroes;
        let mut input = Vec::new();
        let mut expected = Vec::new();
        for index in 0..item_count {
            if blank_separated && index > 0 {
                input.push(String::new());
                expected.push(String::new());
            }
            let marker = format!("{:0width$}", start + index);
            let content = format!("item-{index}");
            input.push(format!("{marker}.{separator}{content}"));
            expected.push(format!("{}.{separator}{content}", index + 1));
        }

        let once = renumber_lists(&input);
        prop_assert_eq!(
            &once,
            &expected,
            "positive padded markers should become an unpadded sequence",
        );
        prop_assert_eq!(
            renumber_lists(&once),
            once,
            "renumbering positive padded markers should be idempotent",
        );
    }

    /// A positive marker with any number of leading zeroes still starts at one.
    #[test]
    fn padded_one_keeps_its_paragraph_interruption_meaning(
        zero_count in 0usize..=16,
    ) {
        let marker = format!("{}1", "0".repeat(zero_count));
        let item = format!("{marker}. first item");
        let input = owned(&["Paragraph text", item.as_str()]);
        let expected = owned(&["Paragraph text", "1. first item"]);

        prop_assert_eq!(
            renumber_lists(&input),
            expected,
            "padded one should be recognized as the paragraph-interrupting value one",
        );
    }
}
