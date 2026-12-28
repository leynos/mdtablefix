//! HTML block boundaries for the wrapping pass.
//!
//! List interruption owns the shared type 1–6 opening grammar. Only wrapping
//! needs the extent of the block and the non-interrupting type 7 condition.

use super::{BlockquotePrefix, FenceTracker, block::BULLET_RE, leading_indent};
use crate::list_interrupt::starts_html_block;

mod end;
use end::End;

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
pub(super) struct HtmlBlock(Option<(End, usize, usize)>);

impl HtmlBlock {
    /// Leaving the opening quote ends its block before processing the new line.
    pub(super) fn continues(&mut self, line: &str, depth: usize) -> bool {
        let Some((end, opening_depth, column)) = &self.0 else {
            return false;
        };
        if end.ends_before(line, depth, (*opening_depth, *column)) {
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
        if !line.contains('<') {
            return false;
        }
        let (line, column) = item_body(line);
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() > 3 || !text.starts_with('<') {
            return false;
        }
        let at_block_boundary = allow_complete_tag || column > 0;
        let Some(end) = End::for_opener(text, at_block_boundary) else {
            return false;
        };
        if !end.closes(text) {
            self.0 = Some((end, depth, column));
        }
        true
    }
}

/// Strip nested item markers and retain the indentation needed to stay inside.
fn item_body(mut line: &str) -> (&str, usize) {
    let mut column = 0;
    while let Some(prefix) = BULLET_RE.captures(line).and_then(|caps| caps.get(1)) {
        column += prefix
            .as_str()
            .chars()
            .map(|ch| if ch == '\t' { 4 } else { 1 })
            .sum::<usize>();
        line = line.get(prefix.end()..).unwrap_or_default();
    }
    (line, column)
}

/// Recognize raw-text ranges before Markdown transformations can alter them.
#[derive(Default)]
pub(crate) struct LiteralTracker {
    /// The Markdown fence tracker must never see literal fence markers in HTML.
    fences: FenceTracker,
    /// Reuse wrapping's closure and container rules.
    block: HtmlBlock,
}

/// Markdown fences remain available for dedicated fence processing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiteralLine {
    /// Available for ordinary processing.
    Markdown,
    /// Fenced code owns the line.
    Fence,
    /// Raw HTML owns the line.
    Raw,
}

impl LiteralTracker {
    /// For example, a line of stars after an opening pre tag remains literal.
    pub(crate) fn observe(&mut self, line: &str) -> LiteralLine {
        let quote = BlockquotePrefix::parse(line);
        let depth = quote.map_or(0, |prefix| prefix.depth());
        let inner = quote.map_or(line, |prefix| prefix.inner());
        if self.block.continues(inner, depth) {
            return LiteralLine::Raw;
        }
        if self.fences.observe_line(line) || self.fences.in_fence(depth) {
            return LiteralLine::Fence;
        }
        if !inner.contains('<') {
            return LiteralLine::Markdown;
        }
        let (body, _) = item_body(inner);
        let text = body.trim_start_matches(' ');
        let raw_opener =
            starts_html_block(text) && matches!(End::for_interrupting_tag(text), End::Raw);
        if raw_opener && self.block.opens(inner, depth, false) {
            LiteralLine::Raw
        } else {
            LiteralLine::Markdown
        }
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
