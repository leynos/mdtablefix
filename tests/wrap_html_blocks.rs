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
        body in prop::collection::vec(prop_oneof![
            "[a-zA-Z _(){};]{0,80}",
            prop::sample::select(vec!["===", "***", "wait...", "|---|---|", "1. item"]).prop_map(str::to_owned),
        ], 1..16),
        (opener, continuation) in prop::sample::select(vec![
            ("", ""), ("- > ", "  > "), ("-\t", "    "), ("> - > ", ">   > "),
        ]),
        width in 8_usize..81,
    ) {
        let mut lines = vec![format!("{opener}<pre><code>")];
        lines.extend(body.iter().map(|line| format!("{continuation}{line}")));
        lines.push(format!("{continuation}</code></pre>"));
        let once = wrap_text(&lines, width);
        prop_assert_eq!(&once, &lines);
        prop_assert_eq!(wrap_text(&once, width), lines);
    }
}

#[rstest]
#[case::setext("<pre>\n===\none\ntwo\n</pre>")]
#[case::list("- <pre><code>\n  one\n  two\n  </code></pre>")]
#[case::nested("- parent\n  - <pre>\n    one\n    two\n    </pre>")]
#[case::outdent("- <pre>\n  one\n  two")]
fn raw_blocks_own_setext_and_list_content(#[case] block: &str) {
    let source = format!("{block}\noutside\nprose");
    let lines: Vec<_> = source.lines().map(str::to_owned).collect();
    let once = wrap_text(&lines, 80);
    assert_eq!(
        once.join("\n"),
        format!("{block}\noutside prose"),
        "only outside prose should join"
    );
    assert_eq!(
        wrap_text(&once, 80),
        once,
        "container boundaries must stay stable"
    );
}

#[rstest]
#[case::wrap(&["--wrap"])]
#[case::fences(&["--wrap", "--fences"])]
#[case::lists(&["--wrap", "--renumber"])]
#[case::breaks(&["--wrap", "--breaks"])]
#[case::ellipsis(&["--wrap", "--ellipsis"])]
#[case::combined(&["--wrap", "--renumber", "--breaks", "--ellipsis", "--fences"])]
fn cli_keeps_raw_content_across_passes(#[case] flags: &[&str]) {
    let source = concat!(
        "<!--\u{E000}mdtablefix-table-0\u{E001}raw-1-->\n",
        "<pre>\n===\none\ntwo\n| a | b |\n|---|---|\n| x | y |\nwait...\n***\n</pre>\n",
        "\n- <pre><code>\n  one\n  two\n  </code></pre>\n",
        "\n- parent\n  - <pre>\n    one\n    two\n    </pre>\n",
    );
    Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix binary builds")
        .args(flags)
        .write_stdin(source)
        .assert()
        .success()
        .stdout(source);
}

#[rstest]
#[case::heading("# Heading\n<custom>\nwait...\n</custom>\n")]
#[case::heading_table("# Heading\n<custom>\n| a | b |\n|---|---|\n| x | y |\n</custom>\n")]
#[case::mixed("- > <pre><code>\n  > wait...\n  > </code></pre>\n")]
#[case::tab("-\t<pre>\n    wait...\n    </pre>\n")]
#[case::wide_item("10. item\n\n    <pre>\n    ***\n    </pre>\n")]
#[case::nested("- parent\n  - item\n\n    <pre>\n    ***\n    </pre>\n")]
#[case::comment("<!--\n| a | b |\n|---|---|\n| x | y |\n-->\n")]
#[case::declaration("<!DOCTYPE html\nwait...\n>\n")]
#[case::processing("<?php\nwait...\n?>\n")]
#[case::cdata("<![CDATA[\nwait...\n]]>\n")]
#[case::block("<div>\nwait...\n</div>\n")]
#[case::complete("<custom-tag>\nwait...\n</custom-tag>\n")]
fn html_boundaries_survive_all_passes(#[case] source: &'static str) {
    for flags in [&["--wrap"][..], &["--wrap", "--breaks", "--ellipsis"][..]] {
        let once = Command::cargo_bin("mdtablefix")
            .expect("the mdtablefix binary builds")
            .args(flags)
            .write_stdin(source)
            .assert()
            .success()
            .stdout(source);
        Command::cargo_bin("mdtablefix")
            .expect("the mdtablefix binary builds")
            .args(flags)
            .write_stdin(once.get_output().stdout.clone())
            .assert()
            .success()
            .stdout(source);
    }
}

#[test]
fn html_openers_keep_their_list_marker_visible() {
    Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix binary builds")
        .args(["--wrap", "--renumber"])
        .write_stdin("1. first\n9. <pre>\n   code\n   </pre>\n7. last\n")
        .assert()
        .success()
        .stdout("1. first\n2. <pre>\n   code\n   </pre>\n3. last\n");
}

#[test]
fn standalone_tables_still_convert_after_protected_html() {
    let source = "<!-- keep -->\n<table>\n<tr><th>Name</th><th>Value</th></tr>\n<tr><td>A</\
                  td><td>B</td></tr>\n</table>\n";
    let result = Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix binary builds")
        .arg("--wrap")
        .write_stdin(source)
        .assert()
        .success();
    let text = String::from_utf8_lossy(&result.get_output().stdout);
    assert!(
        text.starts_with("<!-- keep -->\n|"),
        "expected a converted table after the comment: {text}"
    );
    assert!(
        text.contains("Name") && text.contains("Value"),
        "preserve both headings: {text}"
    );
}
