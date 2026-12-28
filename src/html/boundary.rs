//! Constant-space table boundary tracking, including after source refusal.
//!
//! Only tag names affect depth. Attribute values and comments may span lines,
//! so neither a line-local search nor retaining an entire token is appropriate.

/// Lexical context retained from the preceding source line.
#[derive(Default)]
pub(super) enum Boundary {
    /// Ordinary text between tags.
    #[default]
    Text,
    /// Comments do not expose their contents as markup.
    Comment,
    /// An unfinished tag, optionally inside a quoted attribute.
    Tag(Option<u8>, Option<&'static [u8]>),
    /// A raw-text or escapable raw-text element until its matching end tag.
    Raw(&'static [u8]),
}

impl Boundary {
    /// Count table tags while advancing past complete or partial markup.
    ///
    /// For example, `<td title="</table>">` contributes no closing tag.
    pub(super) fn counts(&mut self, line: &str) -> (usize, usize) {
        let mut bytes = line.as_bytes();
        let mut opens = 0;
        let mut closes = 0;
        while let Some((&byte, rest)) = bytes.split_first() {
            bytes = match self {
                Self::Comment if bytes.starts_with(b"-->") => {
                    *self = Self::Text;
                    bytes.get(3..).unwrap_or_default()
                }
                Self::Tag(quote, raw) => {
                    *self = advance_tag(*quote, *raw, byte);
                    rest
                }
                Self::Raw(name) => {
                    if bytes
                        .strip_prefix(b"</")
                        .is_some_and(|tail| named(tail, name))
                    {
                        *self = Self::Tag(None, None);
                    }
                    rest
                }
                Self::Text if bytes.starts_with(b"<!--") => {
                    *self = Self::Comment;
                    bytes.get(4..).unwrap_or_default()
                }
                Self::Text if byte == b'<' => {
                    let (open, close) = self.start_tag(rest);
                    opens += open;
                    closes += close;
                    rest
                }
                Self::Comment | Self::Text => rest,
            };
        }
        (opens, closes)
    }

    /// The caller consumed a less-than sign. Only a name begins a tag.
    fn start_tag(&mut self, rest: &[u8]) -> (usize, usize) {
        let name = rest.strip_prefix(b"/").unwrap_or(rest);
        if !name.first().is_some_and(u8::is_ascii_alphabetic) {
            return (0, 0);
        }
        let raw = RAW.iter().copied().find(|tag| named(rest, tag));
        *self = Self::Tag(None, raw);
        if !named(name, b"table") {
            (0, 0)
        } else if rest.starts_with(b"/") {
            (0, 1)
        } else {
            (1, 0)
        }
    }
}

/// These elements can contain literal tag spellings without changing depth.
const RAW: &[&[u8]] = &[
    b"script",
    b"style",
    b"title",
    b"textarea",
    b"iframe",
    b"xmp",
];

/// Only an unquoted greater-than sign completes the current tag.
fn advance_tag(quote: Option<u8>, raw: Option<&'static [u8]>, byte: u8) -> Boundary {
    match (quote, byte) {
        (Some(delimiter), ch) if delimiter == ch => Boundary::Tag(None, raw),
        (None, b'"' | b'\'') => Boundary::Tag(Some(byte), raw),
        (None, b'>') => raw.map_or(Boundary::Text, Boundary::Raw),
        _ => Boundary::Tag(quote, raw),
    }
}

/// Require a tag-name boundary so that, for example, `<tableau>` is text.
fn named(name: &[u8], tag: &[u8]) -> bool {
    name.get(..tag.len())
        .is_some_and(|text| text.eq_ignore_ascii_case(tag))
        && name
            .get(tag.len())
            .is_none_or(|&byte| byte.is_ascii_whitespace() || matches!(byte, b'>' | b'/'))
}
