//! HTML block boundaries for the wrapping pass.
//!
//! List interruption owns the shared type 1–6 opening grammar. Only wrapping
//! needs the extent of the block and the non-interrupting type 7 condition.

use super::{
    BlockquotePrefix,
    FenceTracker,
    LinkReferenceMatcher,
    LinkTitleWindow,
    LinkTitleWindowOutcome,
    block::BULLET_RE,
};
use crate::{
    classify::{ClassifyCtx, LineClass, classify_line, structural_content_indent},
    html::extent::TableExtent,
};

mod end;
mod items;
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
pub(super) struct HtmlBlock {
    /// Closure and container of the active HTML block.
    active: Option<(End, usize, usize)>,
    /// List indentation survives intervening blank lines.
    items: items::Items,
}

impl HtmlBlock {
    /// Leaving the opening quote ends its block before processing the new line.
    pub(super) fn continues(&mut self, source: &str, line: &str, depth: usize) -> bool {
        let Some((end, opening_depth, column)) = &self.active else {
            return false;
        };
        if !self.items.contains_quotes(source)
            || end.ends_before(line, depth, (*opening_depth, *column))
        {
            self.active = None;
            return false;
        }
        if end.closes(line) {
            self.active = None;
        }
        true
    }

    /// Open only outside fences. A type 7 tag cannot interrupt ordinary prose.
    pub(super) fn opens(&mut self, line: &str, depth: usize, allow_complete_tag: bool) -> bool {
        let (line, depth, column, marker) = self.items.observe(line, depth);
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() > 3 || !text.starts_with('<') {
            return false;
        }
        let at_block_boundary = allow_complete_tag || marker;
        let Some(end) = End::for_opener(text, at_block_boundary) else {
            return false;
        };
        if !end.closes(text) {
            self.active = Some((end, depth, column));
        }
        true
    }
}

/// Recognize raw-text ranges before Markdown transformations can alter them.
#[derive(Default)]
pub(crate) struct LiteralTracker {
    /// The Markdown fence tracker must never see literal fence markers in HTML.
    fences: FenceTracker,
    /// Reuse wrapping's closure and container rules.
    block: HtmlBlock,
    /// Preserve the existing converter's ownership of table tags and cells.
    tables: TableExtent,
    /// Complete tags cannot interrupt an existing paragraph.
    prose_depth: Option<usize>,
    /// A definition can consume a destination and a title on separate lines.
    links: LinkTitleWindow,
}

/// Markdown fences remain available for dedicated fence processing.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LiteralLine {
    /// Available for ordinary processing.
    Markdown,
    /// Fenced code owns the line.
    Fence,
    /// A new HTML region begins after any Markdown prefix.
    Opener,
    /// HTML owns this continuation line.
    Raw,
}

impl LiteralTracker {
    /// Reuse the wrapper's continuation window so a completed definition
    /// leaves no paragraph that would suppress a following standalone tag.
    fn definition_line(&mut self, inner: &str, depth: usize) -> bool {
        // A definition-shaped line cannot interrupt an existing paragraph.
        if self.prose_depth == Some(depth) {
            return false;
        }
        let matcher = LinkReferenceMatcher::production();
        if self.links.observe_next_line(inner, matcher)
            == Some(LinkTitleWindowOutcome::EmitVerbatim)
        {
            return true;
        }
        if matcher.is_definition(inner) || matcher.is_bare_label_only(inner) {
            self.links.observe_definition(inner, matcher);
            return true;
        }
        false
    }

    /// For example, a line of stars after an opening pre tag remains literal.
    pub(crate) fn observe(&mut self, line: &str) -> LiteralLine {
        let quote = BlockquotePrefix::parse(line);
        let depth = quote.map_or(0, |prefix| prefix.depth());
        let inner = quote.map_or(line, |prefix| prefix.inner());
        if self.block.continues(line, inner, depth) {
            return LiteralLine::Raw;
        }
        if self.fences.observe_line(line) || self.fences.in_fence(depth) {
            self.prose_depth = None;
            self.links.observe_fence_context();
            self.tables = TableExtent::default();
            return LiteralLine::Fence;
        }
        if self.tables.contains(line) || self.definition_line(inner, depth) {
            self.prose_depth = None;
            return LiteralLine::Markdown;
        }
        let continues_prose = self.prose_depth == Some(depth);
        if self.block.opens(inner, depth, !continues_prose) {
            self.prose_depth = None;
            LiteralLine::Opener
        } else {
            let context = if continues_prose {
                ClassifyCtx::following(LineClass::ParagraphText, true)
            } else {
                ClassifyCtx::default()
            };
            self.prose_depth = matches!(
                classify_line(inner, &context),
                LineClass::ParagraphText | LineClass::ListItem
            )
            .then_some(depth);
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
            !block.continues("next", "next", 0),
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
            !block.continues(" \t", " \t", 0),
            "blank line should end standalone HTML"
        );
    }
}
