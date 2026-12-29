//! Unit and differential tests for the production structural scanner kernel.
//!
//! The scalar grammar in `classify_kernel` and the source-line state in
//! `crate::wrap::FenceTracker` recognize fences independently. The tests
//! compare scalar decisions with `crate::wrap::classify_regions` across
//! indentation, delimiter families and closing tails. The caller supplies
//! the quote-depth check because the scalar context stores no depth.

use proptest::prelude::*;
use rstest::rstest;

use crate::classify_kernel::{ClassifyCtxKernel, LineClass, OpenFence, classify_seq};

/// Runs the production kernel for one UTF-8 test line.
fn classify(line: &str, ctx: &ClassifyCtxKernel) -> LineClass {
    classify_seq(&line.chars().collect::<Vec<_>>(), ctx).class
}

/// Checks representative structural classes and close grammar boundaries.
#[rstest]
#[case("2024 revenue", LineClass::ParagraphText)]
#[case("# heading", LineClass::AtxHeading)]
#[case("#123", LineClass::ParagraphText)]
#[case("####### heading", LineClass::ParagraphText)]
#[case("|---|---|", LineClass::TableDelimiter)]
#[case("|  |  |", LineClass::TableRow)]
#[case("```rust", LineClass::FenceMarker)]
#[case("___", LineClass::ThematicBreak)]
#[case("- item", LineClass::ListItem)]
#[case("123456789. item", LineClass::ListItem)]
#[case("1234567890. item", LineClass::ParagraphText)]
#[case("   ", LineClass::Blank)]
#[case(">", LineClass::Blank)]
#[case(">   ", LineClass::Blank)]
#[case("    code", LineClass::Literal)]
#[case("\t_\t_\t_\t", LineClass::Literal)]
#[case(">     > code", LineClass::Literal)]
#[case("> \ttext", LineClass::ParagraphText)]
#[case("\u{00a0}", LineClass::ParagraphText)]
fn classifies_structural_lines(#[case] line: &str, #[case] expected: LineClass) {
    assert_eq!(classify(line, &ClassifyCtxKernel::default()), expected);
}

/// Checks that Setext classification requires prefix agreement.
#[rstest]
#[case(true, LineClass::SetextUnderline)]
#[case(false, LineClass::ThematicBreak)]
fn classifies_setext_according_to_prefix_agreement(
    #[case] prefix_agrees: bool,
    #[case] expected: LineClass,
) {
    let context = ClassifyCtxKernel::following(LineClass::ParagraphText, prefix_agrees);

    assert_eq!(classify("---", &context), expected);
}

/// Checks matching and non-matching fence contents against open-fence state.
#[rstest]
#[case("```", LineClass::FenceMarker)]
#[case("``", LineClass::Literal)]
#[case("~~~", LineClass::Literal)]
#[case("", LineClass::Literal)]
#[case("    ```", LineClass::Literal)]
fn classifies_lines_inside_an_open_fence(#[case] line: &str, #[case] expected: LineClass) {
    let context = ClassifyCtxKernel::in_fence(OpenFence::new('`', 3));

    assert_eq!(classify(line, &context), expected);
}

proptest! {
    /// Keeps every scalar body offset inside its input sequence.
    #[test]
    fn body_start_stays_within_its_character_sequence(chars in prop::collection::vec(any::<char>(), 0..128)) {
        let classified = classify_seq(&chars, &ClassifyCtxKernel::default());

        prop_assert!(classified.body_start.0 <= chars.len());
    }
}

/// Compare the scalar grammar with a real tracker opened one quote deep.
/// The last line witnesses whether the candidate actually closed the span.
#[rstest]
#[case(">   ~~~", true)]
#[case("> ~~~~  ", true)]
#[case("> ~~~\t", true)]
#[case("> ~~~\u{a0}", false)]
#[case("> ~~~rust", false)]
#[case("> ```", false)]
#[case("> ~~", false)]
#[case("> > ~~~", false)]
#[case(">> ~~~", false)]
fn quoted_closers_require_both_depth_and_scalar_agreement(
    #[case] candidate: &str,
    #[case] closes: bool,
) {
    use crate::wrap::{Region, classify_regions};

    let context = ClassifyCtxKernel::in_fence(OpenFence::new('~', 3));
    let scalar_marker = classify(candidate, &context) == LineClass::FenceMarker;
    let same_depth =
        crate::wrap::BlockquotePrefix::parse(candidate).is_some_and(|prefix| prefix.depth() == 1);
    assert_eq!(
        same_depth && scalar_marker,
        closes,
        "scalar grammar with the caller's depth guard for {candidate:?}"
    );
    let (middle, after) = if closes {
        (Region::Delim, Region::Prose)
    } else {
        (Region::Literal, Region::Literal)
    };
    assert_eq!(
        classify_regions(["> ~~~lang", candidate, "> payload"]),
        [Region::Delim, middle, after],
        "the shared kernel should agree on the transition for {candidate:?}"
    );
}

#[rstest]
#[case("```rust linenums")]
#[case("  ~~~")]
#[case("> > ```")]
#[case("> ~~")]
#[case("ordinary prose")]
fn scalar_opener_matches_tracker_on_structural_lines(#[case] line: &str) {
    let scalar = classify(line, &ClassifyCtxKernel::default()) == LineClass::FenceMarker;
    assert_eq!(
        scalar,
        crate::wrap::FenceTracker::new().observe_line(line),
        "both opener grammars should agree on {line:?}"
    );
}

#[test]
fn leaving_a_quote_restarts_recognition_outside_the_old_fence() {
    use crate::wrap::{Region, classify_regions};

    assert_eq!(
        classify_regions(["> ~~~", "~~~", "payload"]),
        [Region::Delim, Region::Delim, Region::Literal],
        "the shallower marker opens a fresh fence instead of closing the quoted one"
    );
}

proptest! {
    /// A closer at the opening depth must satisfy the scalar grammar.
    /// A deeper quote remains literal even with otherwise identical syntax.
    #[test]
    fn scalar_closers_agree_with_the_observed_transition(
        depth in 0_usize..=4,
        deeper in any::<bool>(),
        indent in 0_usize..=2,
        marker in prop_oneof![Just('~'), Just('`')],
        other_family in any::<bool>(),
        opening_len in 3_usize..=7,
        closing_len in 3_usize..=9,
        suffix in prop_oneof![Just(""), Just(" \t"), Just("rust")],
    ) {
        use crate::wrap::{FenceObservation, FenceTracker};

        let mut tracker = FenceTracker::new();
        let opening = format!("{}{}lang", "> ".repeat(depth), marker.to_string().repeat(opening_len));
        prop_assert_eq!(tracker.observe_source_line(&opening), FenceObservation::Opened);
        let closing_marker = match (marker, other_family) {
            ('~', true) => '`',
            (_, true) => '~',
            _ => marker,
        };
        let candidate = format!(
            "{}{}{}{suffix}",
            "> ".repeat(depth + usize::from(deeper)),
            " ".repeat(indent),
            closing_marker.to_string().repeat(closing_len),
        );
        let context = ClassifyCtxKernel::in_fence(OpenFence::new(marker, opening_len));
        let scalar = classify(&candidate, &context) == LineClass::FenceMarker;
        let closes = tracker.observe_source_line(&candidate) == FenceObservation::Closed;
        prop_assert_eq!(closes, !deeper && scalar, "candidate {:?}", candidate);
    }
}

#[test]
fn matching_quote_depth_does_not_imply_matching_marker_offsets() {
    use crate::wrap::{BlockquotePrefix, Region, classify_regions};

    let candidate = "> \u{a0}~~~";
    let prefix = BlockquotePrefix::parse(candidate).expect("a quoted candidate");
    assert_eq!(prefix.depth(), 1, "the candidate matches the opening depth");
    let context = ClassifyCtxKernel::in_fence(OpenFence::new('~', 3));
    assert_eq!(
        classify(candidate, &context),
        LineClass::Literal,
        "the scalar prefix stops at the non-breaking space"
    );
    assert_eq!(
        classify_regions(["> ~~~lang", candidate, "> payload"]),
        [Region::Delim, Region::Delim, Region::Prose],
        "the tracker consumes Unicode whitespace and closes the quoted fence"
    );
}
