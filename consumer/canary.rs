//! Fresh-consumer canary: renumber a list and wrap it.

use mdtablefix::{renumber_lists, wrap_text};

fn main() {
    let lines = ["1. one".to_owned(), "5. two".to_owned()];
    let renumbered = renumber_lists(&lines);
    assert_eq!(renumbered, ["1. one", "2. two"]);
    assert!(!wrap_text(&renumbered, 80).is_empty());
}
