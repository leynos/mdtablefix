//! Higher-level inline Markdown parsing helpers, isolated from tokenizer entry points.

use super::scanning::collect_range;
use crate::wrap::observer::{Event, ObserverHandle};

/// Per-line search state for the forward-only inline tokenizer.
///
/// Reference lookahead can run ahead of the next primary opener on fallback.
/// Each sequence of offsets is non-decreasing independently.
#[derive(Default)]
pub(super) struct LabelSearches {
    /// First label of a link, image or footnote.
    primary: LabelCursor,
    /// Optional second label of a reference-style link.
    reference: LabelCursor,
}

/// Cache one exclusive boundary or exhaustion for increasing opener offsets.
struct LabelCursor {
    /// Exclusive close, zero before the first search or `None` after exhaustion.
    end: Option<usize>,
    /// Total byte coverage of fresh searches, excluding cache hits.
    #[cfg(test)]
    scanned_bytes: usize,
}

impl Default for LabelCursor {
    fn default() -> Self {
        // Zero cannot close a label and forces a scan at the first opener.
        Self {
            end: Some(0),
            #[cfg(test)]
            scanned_bytes: 0,
        }
    }
}

impl LabelCursor {
    /// An intervening `[` clears escape parity, so all openers before the
    /// cached close share it. After exhaustion no later opener can close.
    fn find(&mut self, text: &str, opener: usize) -> Option<usize> {
        if text.as_bytes().get(opener) != Some(&b'[') {
            return None;
        }
        if opener >= self.end? {
            self.end = parse_link_text(text, opener);
            #[cfg(test)]
            {
                self.scanned_bytes += self.end.unwrap_or(text.len()) - opener;
            }
        }
        self.end
    }
}

/// Single-candidate entry point for parser and observer tests.
#[cfg(test)]
fn parse_link_or_image(
    text: &str,
    idx: usize,
    observer: &mut ObserverHandle<'_>,
) -> (String, usize) {
    parse_link_or_image_cached(text, idx, observer, &mut LabelSearches::default())
}

/// Parse a Markdown link or image starting at `i`.
///
/// Recognizes GFM footnote references of the form `[^label]` when they are not
/// followed by a URL. Caret-labelled links such as `[^label](url)` remain links.
///
/// Tracks nested URL parentheses and returns the parsed slice plus its end index.
/// Instrumentation records content-free metadata without exposing document text.
///
/// # Examples
///
/// ```rust,ignore
/// let text = "![alt](a(b)c)";
/// let (tok, idx) = parse_link_or_image_cached(text, 0, &mut None, &mut LabelSearches::default());
/// assert_eq!(tok, "![alt](a(b)c)");
/// assert_eq!(idx, text.len());
/// ```
pub(super) fn parse_link_or_image_cached(
    text: &str,
    mut idx: usize,
    observer: &mut ObserverHandle<'_>,
    labels: &mut LabelSearches,
) -> (String, usize) {
    let start = idx;

    if let Some(text_end) = find_footnote_end(text, idx, observer, &mut labels.primary)
        && is_standalone_footnote_label(text, text_end)
    {
        if let (Some(observer), Some(token)) = (observer.as_deref_mut(), text.get(start..text_end))
        {
            observer.observe(Event::FootnoteReferenceParsed { token });
        }
        return (collect_range(text, start, text_end), text_end);
    }

    if text.get(idx..).is_some_and(|rest| rest.starts_with('!')) {
        idx += '!'.len_utf8();
    }

    let Some(text_end) = labels.primary.find(text, idx) else {
        return fallback_single_char(text, start);
    };

    if text
        .get(text_end..)
        .is_some_and(|rest| rest.starts_with('('))
    {
        if let Some(url_end) = parse_link_url(text, text_end) {
            if let (Some(observer), Some(token)) =
                (observer.as_deref_mut(), text.get(start..url_end))
            {
                let is_image = text.get(start..).is_some_and(|rest| rest.starts_with('!'));
                observer.observe(Event::LinkOrImageParsed { token, is_image });
            }
            return (collect_range(text, start, url_end), url_end);
        }
        // Unbalanced URL: mirror the original behaviour by returning
        // everything through the end of the string.
        return (collect_range(text, start, text.len()), text.len());
    }

    if let Some(reference_end) = labels.reference.find(text, text_end) {
        return (collect_range(text, start, reference_end), reference_end);
    }

    fallback_single_char(text, start)
}

/// Reports whether the footnote label ending at `end` is not followed by a
/// destination.
///
/// A `(` after the label means the source wrote a link whose text merely looks
/// like a footnote, so that pairing belongs to the link path instead.
fn is_standalone_footnote_label(text: &str, end: usize) -> bool {
    !text.get(end..).is_some_and(|rest| rest.starts_with('('))
}

/// Find the closing bracket of a GFM footnote reference from `idx`.
///
/// Escaped characters do not terminate the label, and an unterminated label
/// returns `None` so the tokenizer can fall back to ordinary character input.
fn find_footnote_end(
    text: &str,
    idx: usize,
    observer: &mut ObserverHandle<'_>,
    primary: &mut LabelCursor,
) -> Option<usize> {
    if !starts_footnote_reference(text, idx) {
        report_footnote_end_not_found(observer, idx, "prefix_mismatch");
        return None;
    }

    let Some(end) = primary.find(text, idx) else {
        report_footnote_end_not_found(observer, idx, "unterminated_bracket");
        return None;
    };
    if let (Some(observer), Some(token)) = (observer.as_deref_mut(), text.get(idx..end)) {
        observer.observe(Event::FootnoteLabelRecognized {
            start: idx,
            end,
            token,
        });
    }
    Some(end)
}

/// Reports whether a GFM footnote reference opener begins at `idx`.
///
/// The marker is the literal `[^` pair; anything else leaves the bracket to the
/// link, image, or plain-text paths.
fn starts_footnote_reference(text: &str, idx: usize) -> bool {
    text.get(idx..).is_some_and(|rest| rest.starts_with("[^"))
}

/// Reports that no footnote label was found, naming the reason it failed.
///
/// The event is diagnostic only; it never influences parsing.
fn report_footnote_end_not_found(
    observer: &mut ObserverHandle<'_>,
    start: usize,
    reason: &'static str,
) {
    if let Some(observer) = observer.as_deref_mut() {
        observer.observe(Event::FootnoteEndNotFound { start, reason });
    }
}

/// Find the first unescaped closing bracket of a link or image label.
///
/// The returned byte offset is exclusive and is suitable for continuing into
/// an inline destination or reference label.
pub(super) fn parse_link_text(text: &str, idx: usize) -> Option<usize> {
    if !text.get(idx..).is_some_and(|rest| rest.starts_with('[')) {
        return None;
    }
    let mut cursor = idx + '['.len_utf8();
    let mut preceding_backslash_is_odd = false;
    while cursor < text.len() {
        let ch = text.get(cursor..)?.chars().next()?;
        cursor += ch.len_utf8();
        if ch == ']' && !preceding_backslash_is_odd {
            return Some(cursor);
        }
        preceding_backslash_is_odd = ch == '\\' && !preceding_backslash_is_odd;
    }
    None
}

/// Find the matching closing parenthesis for a link destination.
///
/// Nested parentheses are counted, while escaped parentheses remain literal;
/// an unbalanced destination returns `None` for the caller's fallback path.
pub(super) fn parse_link_url(text: &str, mut idx: usize) -> Option<usize> {
    if !text.get(idx..).is_some_and(|rest| rest.starts_with('(')) {
        return None;
    }
    idx += '('.len_utf8();
    let mut depth = 1;
    let mut preceding_backslash_is_odd = false;
    while idx < text.len() {
        let Some(ch) = text.get(idx..)?.chars().next() else {
            break;
        };
        let is_escaped = preceding_backslash_is_odd;
        idx += ch.len_utf8();
        match ch {
            '(' if !is_escaped => depth += 1,
            ')' if !is_escaped => {
                depth -= 1;
                if depth == 0 {
                    return Some(idx);
                }
            }
            _ => {}
        }
        preceding_backslash_is_odd = ch == '\\' && !preceding_backslash_is_odd;
    }
    None
}

/// Consume exactly one Unicode scalar when a larger Markdown token fails.
///
/// Returning a character boundary keeps tokenisation valid even when the
/// apparent construct begins with malformed or incomplete syntax.
fn fallback_single_char(text: &str, start: usize) -> (String, usize) {
    let next = text
        .get(start..)
        .and_then(|rest| rest.chars().next())
        .map_or(text.len(), |ch| start + ch.len_utf8());
    (collect_range(text, start, next), next)
}

/// Determine whether the character at `idx` begins a Markdown image literal.
///
/// Returns `false` for an offset that is not a character boundary. Without that
/// rejection an interior offset can land, by accident, on a byte that happens
/// to sit just past the multibyte scalar before the `[`, and the caller would
/// then treat a malformed position as a valid image start.
///
/// `checked_add` is required rather than `idx + ch.len_utf8()`: the unchecked
/// addition panics in debug and wraps to `0` in release when `idx` is near
/// `usize::MAX`, and the wrapped index would then be probed as if valid.
///
/// # Examples
///
/// ```rust,ignore
/// assert!(looks_like_image_start("![alt](url)", 0, '!'));
/// assert!(!looks_like_image_start("! not", 0, '!'));
/// // Offset 1 is inside the two-byte `å`, so it is not a boundary.
/// assert!(!looks_like_image_start("å[", 1, '!'));
/// ```
pub(super) fn looks_like_image_start(text: &str, idx: usize, ch: char) -> bool {
    if ch != '!' || !text.is_char_boundary(idx) {
        return false;
    }
    let Some(after_bang) = idx.checked_add(ch.len_utf8()) else {
        return false;
    };
    text.get(after_bang..)
        .is_some_and(|rest| rest.starts_with('['))
}

/// Determine whether a character is considered trailing punctuation.
///
/// The wrapper treats such punctuation as part of the preceding link when
/// wrapping lines.
///
/// # Examples
///
/// ```rust,ignore
/// assert!(is_trailing_punctuation('.'));
/// assert!(is_trailing_punctuation('('));
/// assert!(!is_trailing_punctuation('a'));
/// ```
pub(super) fn is_trailing_punctuation(c: char) -> bool {
    matches!(
        c,
        '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | ']' | '"' | '\''
    )
}

#[cfg(test)]
#[path = "parsing_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "parsing_tracing_snapshots.rs"]
mod parsing_tracing_snapshots;

#[cfg(test)]
#[path = "label_search_tests.rs"]
mod label_search_tests;
