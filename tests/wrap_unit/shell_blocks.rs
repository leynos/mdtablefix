//! Regression guards for issue `#261`: fenced and indented shell blocks
//! must remain byte-identical when `wrap_text` processes surrounding
//! Markdown.

use mdtablefix::wrap::wrap_text;
use rstest::rstest;

/// Guards issue `#261` by asserting both fenced and four-space indented shell
/// blocks remain byte-identical after `wrap_text` processes surrounding
/// Markdown.
#[rstest]
#[case(vec![
    "## Verification".to_owned(),
    String::new(),
    "```bash".to_owned(),
    "set -o pipefail".to_owned(),
    "make check-fmt 2>&1 | tee /tmp/fmt.log".to_owned(),
    "make lint 2>&1 | tee /tmp/lint.log".to_owned(),
    "make test 2>&1 | tee /tmp/test.log".to_owned(),
    "```".to_owned(),
])]
#[case(vec![
    "## Verification".to_owned(),
    "```bash".to_owned(),
    "set -o pipefail".to_owned(),
    "make check-fmt 2>&1 | tee /tmp/fmt.log".to_owned(),
    "make lint 2>&1 | tee /tmp/lint.log".to_owned(),
    "make test 2>&1 | tee /tmp/test.log".to_owned(),
    "```".to_owned(),
])]
#[case(vec![
    "## Verification".to_owned(),
    String::new(),
    "    set -o pipefail".to_owned(),
    "    make check-fmt 2>&1 | tee /tmp/fmt.log".to_owned(),
    "    make lint 2>&1 | tee /tmp/lint.log".to_owned(),
    "    make test 2>&1 | tee /tmp/test.log".to_owned(),
])]
fn wrap_text_preserves_shell_block_after_heading(#[case] input: Vec<String>) {
    assert_eq!(wrap_text(&input, 80), input);
}
