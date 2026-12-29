//! HTML termination rules shared by wrapping and raw-text protection.

use super::{COMPLETE_TAG, structural_content_indent};
use crate::list_interrupt::{RAW_TAGS, starts_html_block};

/// The terminating line belongs to the block except for a blank separator.
pub(super) enum End {
    /// Types 6 and 7 leave the blank for normal paragraph handling.
    Blank,
    /// Types 2–5 include the line containing their delimiter.
    Delimiter(&'static str),
    /// Type 1 includes the closing tag, irrespective of ASCII case.
    Raw,
}

impl End {
    /// A blank separator or a container exit belongs to the next block.
    pub(super) fn ends_before(
        &self,
        line: &str,
        depth: usize,
        (opening_depth, column): (usize, usize),
    ) -> bool {
        let blank = matches!(self, End::Blank)
            && depth == opening_depth
            && line.trim_matches([' ', '\t']).is_empty();
        let left_item =
            column > 0 && !line.trim().is_empty() && structural_content_indent(line, line) < column;
        let left_container = depth < opening_depth || left_item;
        left_container || blank
    }

    /// Only a paragraph boundary admits a non-interrupting standalone tag.
    pub(super) fn for_opener(text: &str, at_block_boundary: bool) -> Option<Self> {
        if starts_html_block(text) {
            Some(Self::for_interrupting_tag(text))
        } else if at_block_boundary && COMPLETE_TAG.is_match(text) {
            Some(Self::Blank)
        } else {
            None
        }
    }

    /// Match the more specific raw and declaration forms before block tags.
    pub(super) fn for_interrupting_tag(text: &str) -> Self {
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
    pub(super) fn closes(&self, line: &str) -> bool {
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
