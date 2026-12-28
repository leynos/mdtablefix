//! HTML block preservation through the public wrapper and CLI.

use assert_cmd::Command;
use mdtablefix::wrap::wrap_text;
use proptest::prelude::*;
use rstest::rstest;

#[rstest]
#[case::raw("<PrE class='sample'>first line\n\n```\nlast line</pRe>")]
#[case::comment("<!-- words here\n\nmore words -->")]
#[case::processing("<?php\n\ncompute something ?>")]
#[case::declaration("<!DOCTYPE html\n\nmore text>")]
#[case::cdata("<![CDATA[some text\n\nmore text]]>")]
#[case::block_tag("<div>\nkeep these words on one line\n</div>\n")]
#[case::complete_tag("   <img alt='a > b' src=x />\nkeep these words together\n")]
#[case::complete_closing_tag("</custom-tag>\nkeep these words together\n")]
#[case::quoted("> <pre>\n> long code line\n> </pre>")]
#[case::quote_exits("> <pre>\n> long code line")]
#[case::fenced_opener("```\n<pre>\n```")]
fn wrapping_resumes_after_html(#[case] block: &str) {
    let source = format!("{block}\none two three four");
    let lines: Vec<_> = source.split('\n').map(str::to_owned).collect();
    let wrapped = wrap_text(&lines, 10);
    assert_eq!(
        wrapped.join("\n"),
        format!("{block}\none two\nthree four"),
        "preserve exactly the HTML region and reflow the following prose"
    );
    assert_eq!(wrap_text(&wrapped, 10), wrapped, "HTML must be stable");
}

#[rstest]
#[case::inline("some words\n<span>\nother words")]
#[case::incomplete("<img alt='a b'\nother words")]
#[case::autolink("<https://example.org>\nother words")]
fn ordinary_text_still_joins(#[case] source: &str) {
    let lines: Vec<_> = source.lines().map(str::to_owned).collect();
    assert_eq!(
        wrap_text(&lines, 80),
        [source.replace('\n', " ")],
        "inline markup should remain part of the paragraph"
    );
}

#[rstest]
#[case::wrap(&["--wrap"])]
#[case::combined(&["--wrap", "--renumber", "--breaks", "--ellipsis", "--fences"])]
fn cli_preserves_image_and_code_blocks(#[case] flags: &[&str]) {
    let source = concat!(
        "<img align=\"right\" width=\"100px\" height=\"100px\" ",
        "src=\"https://example.org/image.png\" alt=\"Logo\">\n\n",
        "<pre><code class=\"language-rust\">\nfn f() {\n    x();\n}\n</code></pre>\n",
    );
    Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix binary builds")
        .args(flags)
        .write_stdin(source)
        .assert()
        .success()
        .stdout(source);
}

proptest! {
    #[test]
    fn raw_html_preserves_line_boundaries(
        body in prop::collection::vec("[a-zA-Z _(){};]{0,80}", 1..16),
        width in 8_usize..81,
    ) {
        let mut lines = vec!["<pre><code>".to_owned()];
        lines.extend(body);
        lines.push("</code></pre>".to_owned());
        let once = wrap_text(&lines, width);
        prop_assert_eq!(&once, &lines);
        prop_assert_eq!(wrap_text(&once, width), lines);
    }
}
