//! Property tests for date-like sequence atomicity during wrapping.
//!
//! These tests exercise the public `wrap_text` behaviour using the same date
//! token strategies as the inline predicate and span-helper unit tests. They
//! complement the example-based cases in `dates.rs` by checking preservation,
//! non-splitting, over-width fallback, and partial-date rejection across a
//! generated set of English prose date forms.

use mdtablefix::wrap::wrap_text;
use proptest::prelude::*;

use crate::date_strategies::{date_sequence_tokens_strategy, month_name_strategy, year_strategy};

fn prose_prefix_strategy() -> BoxedStrategy<String> {
    prop::collection::vec(
        prop::string::string_regex("[a-z]{3,8}")
            .expect("failed to build prose word regex strategy"),
        1..=6,
    )
    .prop_map(|words| words.join(" "))
    .boxed()
}

fn has_adjacent_line_date_split(output: &[String], date: &str) -> bool {
    output
        .iter()
        .zip(output.iter().skip(1))
        .any(|(left, right)| {
            date.char_indices().skip(1).any(|(split, _)| {
                date.split_at_checked(split)
                    .is_some_and(|(prefix, suffix)| {
                        left.ends_with(prefix) && right.trim_start().starts_with(suffix)
                    })
            })
        })
}

proptest! {
    #[test]
    fn prop_wrap_text_never_splits_fitting_date(
        (tokens, prefix) in (date_sequence_tokens_strategy(), prose_prefix_strategy()),
    ) {
        let date = tokens.join("");
        let input = format!("{prefix} {date} afterwards.");
        let output = wrap_text(&[input], date.chars().count() + 2);
        prop_assert!(output.iter().any(|line| line.contains(&date)));
    }

    #[test]
    fn prop_wrap_text_date_not_split_across_adjacent_lines(
        (tokens, prefix) in (date_sequence_tokens_strategy(), prose_prefix_strategy()),
    ) {
        let date = tokens.join("");
        let input = format!("{prefix} {date} afterwards.");
        let output = wrap_text(&[input], date.chars().count() + 2);
        prop_assert!(!has_adjacent_line_date_split(&output, &date));
    }

    #[test]
    fn prop_wrap_text_content_preserved(
        (tokens, prefix) in (date_sequence_tokens_strategy(), prose_prefix_strategy()),
    ) {
        let date = tokens.join("");
        let input = format!("{prefix} {date}.");
        let width = date.chars().count() + prefix.chars().count() + 4;
        let output = wrap_text(std::slice::from_ref(&input), width);
        prop_assert_eq!(output.join(" "), input);
    }

    #[test]
    fn prop_wrap_text_over_width_date_produces_nonempty_output(
        tokens in date_sequence_tokens_strategy(),
    ) {
        let date = tokens.join("");
        let output = wrap_text(std::slice::from_ref(&date), 1);
        prop_assert!(!output.is_empty());
        prop_assert!(output.iter().any(|line| line.contains(&date)));
    }

    #[test]
    fn prop_wrap_text_more_width_never_increases_line_count(
        (tokens, prefix, extra_width) in (
            date_sequence_tokens_strategy(),
            prose_prefix_strategy(),
            0usize..=20usize,
        ),
    ) {
        let date = tokens.join("");
        let input = format!("{prefix} {date} afterwards.");
        let width = date.chars().count() + extra_width;
        let narrower = wrap_text(std::slice::from_ref(&input), width).len();
        let wider = wrap_text(std::slice::from_ref(&input), width + 1).len();
        prop_assert!(wider <= narrower);
    }

    #[test]
    fn prop_partial_month_year_not_grouped(
        (month, year) in (month_name_strategy(), year_strategy()),
    ) {
        let input = format!("Plan around {month} {year} carefully.");
        let target = format!("{month} {year}");
        let (before_year, _) = input.split_once(&year)
            .ok_or_else(|| TestCaseError::fail("generated year must appear in the input"))?;
        let width = before_year.chars().count();
        let output = wrap_text(std::slice::from_ref(&input), width);
        prop_assert!(output.iter().all(|line| !line.contains(&target)));
        prop_assert_eq!(output.join(" "), input);
    }
}
