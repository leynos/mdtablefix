//! Inline footnote helpers.
//!
//! Handles inline reference detection and heading detection so the
//! top-level converter can focus on orchestration.

use std::sync::LazyLock;

use regex::{Captures, Match, Regex};
use tracing::debug;

/// Matches punctuation followed by a bare numeric reference in prose.
///
/// The punctuation and surrounding text are captured so replacement preserves
/// the source layout while changing only the reference marker.
static INLINE_FN_RE: LazyLock<Regex> = lazy_regex!(
    r"(?P<pre>^|[^0-9])(?P<punc>[.!?);:])(?P<style>[*_]*)(?P<num>\d+)(?P<boundary>\s|$)",
    "inline footnote reference pattern should compile",
);

/// Matches the alternate `number:` spelling used for inline references.
///
/// Its captures retain whitespace, emphasis, and extra colons because those
/// belong to the source syntax and must survive conversion.
static COLON_FN_RE: LazyLock<Regex> = lazy_regex!(
    r"(?P<pre>^|[^0-9])\s+(?P<style>[*_]*)(?P<num>\d+)\s*:(?P<colons>:*)(?P<boundary>\s|[[:punct:]]|$)",
    "space-colon footnote reference pattern should compile",
);

/// Recognises an ATX heading prefix before inline footnote conversion.
///
/// Heading lines are passed through so a heading's numeric text is not treated
/// as a prose reference.
static ATX_HEADING_RE: LazyLock<Regex> = lazy_regex!(
    r"(?x)
        ^\s*
        (?:>+\s*)*
        (?:[-*+]\s+|\d+[.)]\s+)*
        \#{1,6}
        (?:\s|$)
    ",
    "atx heading prefix",
);

/// Borrowed captures that reconstruct one prose footnote without moving text.
///
/// Each slice names a source boundary, so replacement can preserve punctuation
/// and emphasis exactly while changing only the numeric reference.
#[derive(Clone, Copy)]
struct InlineFootnote<'a> {
    /// Text preceding the punctuation or whitespace that introduced the number.
    pre: &'a str,
    /// Punctuation that separates prose from the reference number.
    punc: &'a str,
    /// Emphasis markers that belong immediately before the reference.
    style: &'a str,
    /// Digits that identify the source footnote.
    num: &'a str,
    /// Boundary text retained after the generated reference.
    boundary: &'a str,
}

/// Copies the named captures needed to rebuild an inline footnote reference.
///
/// Keeping these slices borrowed from the regex match avoids changing text
/// while the replacement callback is still deciding how to render it.
#[inline]
fn capture_parts<'a>(caps: &'a Captures<'a>) -> InlineFootnote<'a> {
    InlineFootnote {
        pre: capture_or_empty(caps, "pre"),
        punc: capture_or_empty(caps, "punc"),
        style: capture_or_empty(caps, "style"),
        num: capture_or_empty(caps, "num"),
        boundary: capture_or_empty(caps, "boundary"),
    }
}

/// Reads a required regex group, reporting a broken pattern contract.
fn capture_or_empty<'h>(caps: &Captures<'h>, name: &'static str) -> &'h str {
    required_capture(caps, name, "capture_parts").map_or("", |matched| matched.as_str())
}

/// Reads a named capture and logs when a pattern contract is broken.
fn required_capture<'h>(
    caps: &Captures<'h>,
    name: &'static str,
    operation: &'static str,
) -> Option<Match<'h>> {
    caps.name(name).or_else(|| {
        debug!(
            operation,
            capture = name,
            "required inline footnote capture missing",
        );
        None
    })
}

/// Renders captured source pieces as a GFM footnote reference.
///
/// The original punctuation, emphasis, and boundary are retained so replacing
/// a number does not alter adjacent prose.
#[inline]
fn build_footnote(parts: InlineFootnote<'_>) -> String {
    format!(
        "{}{}{}[^{}]{}",
        parts.pre, parts.punc, parts.style, parts.num, parts.boundary
    )
}

/// Captured portions needed to rebuild one colon-form footnote.
struct ColonFootnoteParts<'a> {
    /// Text captured before the gap.
    pre: &'a str,
    /// Spacing retained after applying the alphanumeric prefix rule.
    gap: &'a str,
    /// Formatting marker retained around the reference.
    style: &'a str,
    /// Decimal digits identifying the footnote.
    number: &'a str,
    /// Colon sequence captured after the number.
    colons: &'a str,
    /// Trailing match boundary preserved in the rewritten text.
    boundary: &'a str,
}

/// Reads the required captures and preserved gap from a colon-form match.
fn colon_footnote_parts<'h>(
    caps: &Captures<'h>,
    matched: &'h str,
    match_start: usize,
) -> Option<ColonFootnoteParts<'h>> {
    let number = required_capture(caps, "num", "rewrite_colon_footnote")?;
    let style = required_capture(caps, "style", "rewrite_colon_footnote")?;
    let style_start = style.start() - match_start;
    let pre = required_capture(caps, "pre", "rewrite_colon_footnote")?;
    let colons = required_capture(caps, "colons", "rewrite_colon_footnote")?;
    let boundary = required_capture(caps, "boundary", "rewrite_colon_footnote")?;
    let pre = pre.as_str();
    let Some(captured_gap) = matched.get(pre.len()..style_start) else {
        debug!(
            operation = "rewrite_colon_footnote",
            start = pre.len(),
            end = style_start,
            matched_bytes = matched.len(),
            "inline footnote capture range unavailable",
        );
        return None;
    };
    let gap = if pre.is_empty() {
        captured_gap
    } else if pre.chars().last().is_some_and(char::is_alphanumeric) {
        ""
    } else {
        captured_gap
    };
    Some(ColonFootnoteParts {
        pre,
        gap,
        style: style.as_str(),
        number: number.as_str(),
        colons: colons.as_str(),
        boundary: boundary.as_str(),
    })
}

/// Rewrites one `number:` match as a definition header plus its trailing text.
///
/// `matched` is the whole match, supplied by the caller so this helper never
/// re-fetches it. Missing required captures or an unavailable capture range
/// leave the matched text unchanged at the replacement boundary.
fn rewrite_colon_footnote<'h>(
    caps: &Captures<'h>,
    matched: &'h str,
    match_start: usize,
) -> Option<String> {
    let parts = colon_footnote_parts(caps, matched, match_start)?;
    Some(format!(
        "{}{}{}[^{}]:{}{}",
        parts.pre, parts.gap, parts.style, parts.number, parts.colons, parts.boundary
    ))
}

/// Convert inline numeric references into Markdown footnote syntax.
pub(super) fn convert_inline(text: &str) -> String {
    let out = INLINE_FN_RE.replace_all(text, |caps: &Captures| build_footnote(capture_parts(caps)));
    COLON_FN_RE
        .replace_all(&out, |caps: &Captures| {
            let Some(whole) = caps.get(0) else {
                debug!(
                    operation = "convert_inline",
                    capture = "0",
                    "whole inline footnote match missing",
                );
                return String::new();
            };
            let matched = whole.as_str();
            let match_start = whole.start();
            rewrite_colon_footnote(caps, matched, match_start)
                .unwrap_or_else(|| matched.to_string())
        })
        .into_owned()
}

/// Determine whether a string is the prefix of an ATX heading.
pub(super) fn is_atx_heading_prefix(s: &str) -> bool { ATX_HEADING_RE.is_match(s) }

#[cfg(test)]
#[path = "inline_tests.rs"]
mod tests;
