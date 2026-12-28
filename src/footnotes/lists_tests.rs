//! Tests for trailing footnote-list recognition and conversion.

use proptest::prelude::*;

use super::{convert_block, has_existing_footnote_block, has_h2_heading_before};

#[test]
fn convert_block_leaves_unqualified_trailing_text_unchanged() {
    let mut lines = vec!["## Footnotes".to_owned(), "ordinary prose".to_owned()];
    let original = lines.clone();

    convert_block(&mut lines);

    assert_eq!(
        lines, original,
        "ordinary trailing prose must not be changed into a footnote block"
    );
}

proptest! {
    #[test]
    fn list_helpers_handle_arbitrary_lines_and_start_indices(
        lines in proptest::collection::vec(any::<String>(), 0..=24),
        start in any::<usize>(),
    ) {
        let mut converted = lines.clone();
        convert_block(&mut converted);
        prop_assert_eq!(
            converted.len(),
            lines.len(),
            "list conversion must preserve the input line count"
        );

        let _has_heading = has_h2_heading_before(&lines, start);
        let _has_definition = has_existing_footnote_block(&lines, start);
    }
}
