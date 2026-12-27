//! Exercise interacting stages with every optional transform enabled.

use super::idempotence_harness::{FLAG_POOL, format_twice};

#[test]
fn mixed_markdown_reaches_a_fixed_point_with_all_flags() {
    let source = include_str!("../data/composition-witness.dat");
    let (first, second) = format_twice(source, FLAG_POOL);
    for marker in [
        "# Composition",
        "```rust\nliteral...\n```",
        "ellipsis…",
        "2. Next",
        "[^1]: A short note.",
    ] {
        assert!(
            first.contains(marker),
            "expected the first traversal to produce {marker:?} in {first:?}"
        );
    }
    assert_eq!(
        first, second,
        "the second traversal changed the mixed input"
    );
}
