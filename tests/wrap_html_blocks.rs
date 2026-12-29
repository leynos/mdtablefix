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

/// Supported combinations of passes that must leave HTML payloads alone.
#[derive(Clone, Copy, Debug)]
enum Passes {
    /// Wrap without optional passes.
    Wrap,
    /// Normalize fenced code.
    Fences,
    /// Renumber ordered lists.
    Lists,
    /// Format thematic breaks.
    Breaks,
    /// Replace ellipses.
    Ellipsis,
    /// Enable all four optional passes together.
    Combined,
}

impl Passes {
    /// Every case includes wrapping, with the selected earlier passes enabled.
    fn flags(self) -> &'static [&'static str] {
        match self {
            Self::Wrap => &["--wrap"],
            Self::Fences => &["--wrap", "--fences"],
            Self::Lists => &["--wrap", "--renumber"],
            Self::Breaks => &["--wrap", "--breaks"],
            Self::Ellipsis => &["--wrap", "--ellipsis"],
            Self::Combined => &["--wrap", "--renumber", "--breaks", "--ellipsis", "--fences"],
        }
    }
}

#[rstest]
#[case::wrap(Passes::Wrap)]
#[case::combined(Passes::Combined)]
fn cli_preserves_image_and_code_blocks(#[case] passes: Passes) {
    let source = concat!(
        "<img align=\"right\" width=\"100px\" height=\"100px\" ",
        "src=\"https://example.org/image.png\" alt=\"Logo\">\n\n",
        "<pre><code class=\"language-rust\">\nfn f() {\n    x();\n}\n</code></pre>\n",
    );
    Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix binary builds")
        .args(passes.flags())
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
#[case::wrap(Passes::Wrap)]
#[case::fences(Passes::Fences)]
#[case::lists(Passes::Lists)]
#[case::breaks(Passes::Breaks)]
#[case::ellipsis(Passes::Ellipsis)]
#[case::combined(Passes::Combined)]
fn cli_keeps_raw_content_across_passes(#[case] passes: Passes) {
    let source = concat!(
        "<!--\u{E000}mdtablefix-table-0\u{E001}raw-1-->\n",
        "<pre>\n===\none\ntwo\n| a | b |\n|---|---|\n| x | y |\nwait...\n***\n</pre>\n",
        "\n- <pre><code>\n  one\n  two\n  </code></pre>\n",
        "\n- parent\n  - <pre>\n    one\n    two\n    </pre>\n",
    );
    Command::cargo_bin("mdtablefix")
        .expect("the mdtablefix binary builds")
        .args(passes.flags())
        .write_stdin(source)
        .assert()
        .success()
        .stdout(source);
}

#[rstest]
#[case::definition("[foo]: /url\n<custom>\nwait...\n</custom>\n")]
#[case::continued_definition("[foo]:\n  /url\n  \"title\"\n<custom>\nwait...\n</custom>\n")]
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

/// Construct the same numbered list before or after changing its final marker.
fn numbered_block(position: usize, marker: usize) -> String {
    let mut lines: Vec<_> = (1..position)
        .map(|index| format!("{index}. first"))
        .collect();
    let indent = " ".repeat(marker.to_string().len() + 2);
    lines.push(format!(
        "{marker}. <pre>\n{indent}wait...\n{indent}</pre>\n"
    ));
    lines.join("\n")
}

#[rstest]
#[case::grows(10, 1)]
#[case::shrinks(2, 10)]
fn renumbered_html_keeps_its_item(#[case] position: usize, #[case] marker: usize) {
    check_twice(Transformation {
        source: numbered_block(position, marker),
        expected: numbered_block(position, position),
    });
}

#[test]
fn quote_after_list_exit_is_markdown() {
    check_twice(Transformation {
        source: "- > <pre>\n  > code\n> outside wait...\n".to_owned(),
        expected: "- > <pre>\n  > code\n> outside wait…\n".to_owned(),
    });
}

/// A document and the fixed point expected after the first CLI pass.
struct Transformation {
    /// Unformatted Markdown.
    source: String,
    /// Expected output of both passes.
    expected: String,
}

/// Check the intended transformation first, then feed real CLI output back in.
fn check_twice(case: Transformation) {
    let mut input = case.source.into_bytes();
    for _ in 0..2 {
        let output = Command::cargo_bin("mdtablefix")
            .expect("the mdtablefix binary builds")
            .args(["--wrap", "--renumber", "--ellipsis"])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(case.expected.clone());
        input = output.get_output().stdout.clone();
    }
}

proptest! {
    #[test]
    fn list_width_and_quote_exit_survive_reprocessing(
        position in 1_usize..14,
        marker in 1_usize..120,
        depth in 1_usize..4,
    ) {
        let quotes = "> ".repeat(depth);
        let source = numbered_block(position, marker);
        let expected = numbered_block(position, position);
        let suffix = format!("\n- {quotes}<pre>\n  {quotes}wait...\n{quotes}outside");
        let input: Vec<_> = format!("{source}{suffix}...").lines().map(str::to_owned).collect();
        let opts = mdtablefix::Options {
            wrap: true, renumber: true, ellipsis: true, ..Default::default()
        };
        let once = mdtablefix::process_stream_opts(&input, opts);
        prop_assert_eq!(once.join("\n"), format!("{expected}{suffix}…"));
        prop_assert_eq!(mdtablefix::process_stream_opts(&once, opts), once);
    }
}

/// The first tab crosses the old three-column prefix. Only its last space
/// belongs to the payload, together with every subsequent tab.
fn tabbed_item(tabs: usize) -> Transformation {
    let literal = "\t".repeat(tabs);
    Transformation {
        source: numbered_block(10, 1).replace("   wait", &format!("\t{literal}wait")),
        expected: numbered_block(10, 10).replace("    wait", &format!("     {literal}wait")),
    }
}

#[test]
fn growing_marker_keeps_payload_tabs() { check_twice(tabbed_item(1)); }

/// A blank line allows a real definition to precede a standalone HTML block.
fn definition_boundary(boundary: bool, label: usize) -> Transformation {
    let separator = if boundary { "\n\n" } else { "\n" };
    let source = format!("paragraph{separator}[foo{label}]: /url\n<custom>\nwait...\n</custom>\n");
    let expected = if boundary {
        source.clone()
    } else {
        source.replace("...", "…")
    };
    Transformation { source, expected }
}

#[rstest]
#[case::paragraph(false)]
#[case::definition(true)]
fn definition_requires_a_block_boundary(#[case] boundary: bool) {
    check_twice(definition_boundary(boundary, 1));
}

proptest! {
    #[test]
    fn raw_payload_and_definition_boundaries_are_stable(
        tabs in 1_usize..12,
        boundary in any::<bool>(),
        label in 1_usize..1000,
    ) {
        let opts = mdtablefix::Options {
            wrap: true, renumber: true, ellipsis: true, ..Default::default()
        };
        for case in [tabbed_item(tabs), definition_boundary(boundary, label)] {
            let input: Vec<_> = case.source.lines().map(str::to_owned).collect();
            let once = mdtablefix::process_stream_opts(&input, opts);
            prop_assert_eq!(once.join("\n"), case.expected.trim_end());
            prop_assert_eq!(mdtablefix::process_stream_opts(&once, opts), once);
        }
    }
}
