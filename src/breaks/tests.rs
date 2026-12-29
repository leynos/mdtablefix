//! Unit tests for thematic-break formatting.

use std::{
    borrow::Cow,
    sync::{Arc, Barrier},
    thread,
};

use super::*;

macro_rules! assert_borrowed_value {
    ($line:expr, $expected:expr $(,)?) => {
        match $line {
            Cow::Borrowed(value) => assert_eq!(*value, $expected, "borrowed line differs"),
            Cow::Owned(value) => panic!("expected borrowed value, got owned {value:?}"),
        }
    };
}

#[test]
fn basic_formatting() {
    let input = ["foo", "***", "bar"].map(str::to_owned);
    let output = format_breaks(&input);
    let [first, middle, last] = output.as_slice() else {
        panic!("expected three formatted lines, got {}", output.len());
    };

    assert_borrowed_value!(first, "foo");
    assert_borrowed_value!(middle, THEMATIC_BREAK_LINE.as_str());
    assert_borrowed_value!(last, "bar");
}

/// A break inside an item is rewritten with its indentation, so the output
/// owns its text; only breaks outside every item borrow the shared static.
#[test]
fn a_break_inside_a_wide_item_is_owned() {
    let input = vec!["10. item".to_string(), "    ***".to_string()];
    let output = format_breaks(&input);

    assert!(
        matches!(output.as_slice(), [_, Cow::Owned(value)] if value.starts_with("    _")),
        "expected an owned, indented break after the marker, got {output:?}"
    );
}

#[test]
fn ignores_fenced_code() {
    let input = ["```", "---", "```"].map(str::to_owned);
    let output = format_breaks(&input);
    let [opening, middle, closing] = output.as_slice() else {
        panic!("expected three formatted lines, got {}", output.len());
    };

    assert_borrowed_value!(opening, "```");
    assert_borrowed_value!(middle, "---");
    assert_borrowed_value!(closing, "```");
}

#[test]
fn lazylock_initialisation_is_race_safe() {
    const THREADS: usize = 16;

    // Document the application's reliance on the stdlib race-safety guarantee.
    let barrier = Arc::new(Barrier::new(THREADS));
    let handles = (0..THREADS)
        .map(|_| {
            let start_barrier = Arc::clone(&barrier);
            thread::spawn(move || {
                let input = vec!["---".to_owned()];
                start_barrier.wait();

                let output = format_breaks(&input);
                let [Cow::Borrowed(value)] = output.as_slice() else {
                    panic!("expected one borrowed break line, got {output:?}");
                };
                assert_eq!(*value, THEMATIC_BREAK_LINE.as_str(), "incorrect break text");
                assert_eq!(value.len(), THEMATIC_BREAK_LEN, "incorrect break width");
                assert!(
                    std::ptr::eq(*value, THEMATIC_BREAK_LINE.as_str()),
                    "break must borrow the shared static"
                );
                value.as_ptr() as usize
            })
        })
        .collect::<Vec<_>>();

    let pointers = handles
        .into_iter()
        .map(|handle| handle.join().expect("thread must complete"))
        .collect::<Vec<_>>();

    assert!(
        pointers
            .iter()
            .all(|pointer| *pointer == THEMATIC_BREAK_LINE.as_ptr() as usize),
        "every worker must borrow the same static"
    );
}
