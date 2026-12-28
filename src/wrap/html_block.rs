//! HTML block boundaries for the wrapping pass.
//!
//! List interruption owns the shared type 1–6 opening grammar. Only wrapping
//! needs the extent of the block and the non-interrupting type 7 condition.

use crate::list_interrupt::{RAW_TAGS, starts_html_block};

/// A complete tag on its own line. Quoted values may contain angle brackets.
static COMPLETE_TAG: std::sync::LazyLock<regex::Regex> = lazy_regex!(
    concat!(
        r"^<(?:/[A-Za-z][A-Za-z0-9-]*[ \t]*|",
        r"[A-Za-z][A-Za-z0-9-]*",
        r"(?:[ \t]+[A-Za-z_:][A-Za-z0-9_.:-]*",
        r#"(?:[ \t]*=[ \t]*(?:[^ \t"'=`<>]+|"[^"]*"|'[^']*'))?)*"#,
        r"[ \t]*/?)>[ \t]*$",
    ),
    "complete HTML tag pattern should compile",
);

/// End condition and enclosing quote depth of the active block, if any.
#[derive(Default)]
pub(super) struct HtmlBlock(Option<(End, usize)>);

/// The terminating line belongs to the block except for a blank separator.
enum End {
    /// Types 6 and 7 leave the blank for normal paragraph handling.
    Blank,
    /// Types 2–5 include the line containing their delimiter.
    Delimiter(&'static str),
    /// Type 1 includes the closing tag, irrespective of ASCII case.
    Raw,
}

impl End {
    /// Match the more specific raw and declaration forms before block tags.
    fn for_interrupting_tag(text: &str) -> Self {
        if text.starts_with("<!--") {
            Self::Delimiter("-->")
        } else if text.starts_with("<?") {
            Self::Delimiter("?>")
        } else if text.starts_with("<![CDATA[") {
            Self::Delimiter("]]>")
        } else if text.starts_with("<!") {
            Self::Delimiter(">")
        } else if RAW_TAGS.iter().any(|name| {
            text.get(1..=name.len())
                .is_some_and(|tag| tag.eq_ignore_ascii_case(name))
        }) {
            Self::Raw
        } else {
            Self::Blank
        }
    }

    /// Check the opener as well as each subsequent line for an inclusive end.
    fn closes(&self, line: &str) -> bool {
        match self {
            Self::Blank => false,
            Self::Delimiter(marker) => line.contains(*marker),
            Self::Raw => line.split("</").skip(1).any(|tail| {
                RAW_TAGS.iter().any(|name| {
                    tail.get(..name.len())
                        .is_some_and(|tag| tag.eq_ignore_ascii_case(name))
                        && tail.as_bytes().get(name.len()) == Some(&b'>')
                })
            }),
        }
    }
}

impl HtmlBlock {
    /// Leaving the opening quote ends its block before processing the new line.
    pub(super) fn continues(&mut self, line: &str, depth: usize) -> bool {
        let Some((end, opening_depth)) = &self.0 else {
            return false;
        };
        let blank = matches!(end, End::Blank)
            && depth == *opening_depth
            && line.trim_matches([' ', '\t']).is_empty();
        if depth < *opening_depth || blank {
            self.0 = None;
            return false;
        }
        if end.closes(line) {
            self.0 = None;
        }
        true
    }

    /// Open only outside fences. A type 7 tag cannot interrupt ordinary prose.
    pub(super) fn opens(&mut self, line: &str, depth: usize, allow_complete_tag: bool) -> bool {
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() > 3 || !text.starts_with('<') {
            return false;
        }
        let end = if starts_html_block(text) {
            End::for_interrupting_tag(text)
        } else if allow_complete_tag && COMPLETE_TAG.is_match(text) {
            End::Blank
        } else {
            return false;
        };
        if !end.closes(text) {
            self.0 = Some((end, depth));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    //! Opening-line termination and paragraph interruption boundaries.

    use rstest::rstest;

    use super::HtmlBlock;

    #[rstest]
    #[case("<pre>literal</pre>")]
    #[case("<!-- comment -->")]
    #[case("<?target?>")]
    #[case("<!DOCTYPE html>")]
    #[case("<![CDATA[content]]>")]
    fn a_complete_delimited_block_does_not_consume_prose(#[case] opener: &str) {
        let mut block = HtmlBlock::default();
        assert!(
            block.opens(opener, 0, false),
            "{opener} should interrupt prose"
        );
        assert!(
            !block.continues("next", 0),
            "{opener} should close on its opening line"
        );
    }

    #[test]
    fn complete_tags_need_a_paragraph_boundary() {
        let mut block = HtmlBlock::default();
        let image = "<img alt='a > b' src=x>";
        assert!(
            !block.opens(image, 0, false),
            "inline image should stay in prose"
        );
        assert!(
            block.opens(image, 0, true),
            "standalone image should open HTML"
        );
        assert!(
            !block.continues(" \t", 0),
            "blank line should end standalone HTML"
        );
    }
}
