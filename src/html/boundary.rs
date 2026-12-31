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
    /// Comments and CDATA hide markup until their respective terminators.
    Opaque(&'static [u8]),
    /// An unfinished tag, optionally inside a quoted attribute.
    Tag(Option<u8>, Tag),
    /// A raw-text or escapable raw-text element until its matching end tag.
    Raw(&'static [u8]),
}

/// A tag affects the scanner only when its unquoted terminator arrives.
#[derive(Clone, Copy)]
pub(super) enum Tag {
    /// A table opener increases the nesting depth.
    Open,
    /// A table end tag closes one nesting level.
    Close,
    /// The named element hides markup until its matching end tag.
    Raw(&'static [u8]),
    /// An ordinary tag leaves the table depth unchanged.
    Other,
}

impl Boundary {
    /// An opening table tag may continue on the next source line.
    pub(super) fn pending_open(&self) -> bool { matches!(self, Self::Tag(_, Tag::Open)) }

    /// Count table tags while advancing past complete or partial markup.
    ///
    /// For example, `<td title="</table>">` contributes no closing tag.
    pub(super) fn counts(&mut self, line: &str) -> (usize, usize) {
        let mut bytes = line.as_bytes();
        let mut opens = 0;
        let mut closes = 0;
        while let Some((&byte, rest)) = bytes.split_first() {
            bytes = match self {
                Self::Opaque(end) if bytes.starts_with(end) => {
                    let tail = bytes.get(end.len()..).unwrap_or_default();
                    *self = Self::Text;
                    tail
                }
                Self::Tag(None, tag) if byte == b'>' => {
                    opens += usize::from(matches!(tag, Tag::Open));
                    closes += usize::from(matches!(tag, Tag::Close));
                    *self = Self::after_tag(*tag);
                    rest
                }
                Self::Tag(quote, _) => {
                    *quote = advance_quote(*quote, byte);
                    rest
                }
                Self::Raw(name) => {
                    if bytes
                        .strip_prefix(b"</")
                        .is_some_and(|tail| named(tail, name))
                    {
                        *self = Self::Tag(None, Tag::Other);
                    }
                    rest
                }
                Self::Text if byte == b'<' => self.begin_markup(rest),
                Self::Opaque(_) | Self::Text => rest,
            };
        }
        (opens, closes)
    }

    /// After a less-than sign, distinguish opaque sections from ordinary tags.
    fn begin_markup<'a>(&mut self, rest: &'a [u8]) -> &'a [u8] {
        if let Some(tail) = rest.strip_prefix(b"!--") {
            *self = Self::Opaque(b"-->");
            tail
        } else if let Some(tail) = rest.strip_prefix(b"![CDATA[") {
            *self = Self::Opaque(b"]]>");
            tail
        } else {
            self.start_tag(rest);
            rest
        }
    }

    /// Only a completed raw-text opener changes how the next byte is read.
    fn after_tag(tag: Tag) -> Self {
        match tag {
            Tag::Raw(name) => Self::Raw(name),
            _ => Self::Text,
        }
    }

    /// The caller consumed a less-than sign. Only a name begins a tag.
    fn start_tag(&mut self, rest: &[u8]) {
        let name = rest.strip_prefix(b"/").unwrap_or(rest);
        if name.first().is_some_and(u8::is_ascii_alphabetic) {
            let tag = if named(rest, b"table") {
                Tag::Open
            } else if named(rest, b"/table") {
                Tag::Close
            } else {
                RAW.iter()
                    .copied()
                    .find(|tag| named(rest, tag))
                    .map_or(Tag::Other, Tag::Raw)
            };
            *self = Self::Tag(None, tag);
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

/// Keep the current delimiter until the matching quote.
fn advance_quote(quote: Option<u8>, byte: u8) -> Option<u8> {
    match (quote, byte) {
        (Some(delimiter), ch) if delimiter == ch => None,
        (None, b'"' | b'\'') => Some(byte),
        _ => quote,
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
