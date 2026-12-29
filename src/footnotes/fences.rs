//! Preserve source code regions during inline footnote conversion.
//!
//! The inline adapter observes complete source lines before tokenization. This
//! guard retains indented code and delegates persistent fence transitions to
//! the shared tracker, including blockquote depth and closing delimiters.
//! It is private to the inline footnote pass and does not change the scanner.
use crate::wrap::FenceTracker;

/// Preserve indented code without letting it open a persistent source fence.
/// For example, four spaces before a marker leave later prose unprotected.
pub(super) fn inline_literal_line(fences: &mut FenceTracker, line: &str) -> bool {
    // The blockquote parser consumes all spacing after its final marker.
    // Recover that suffix, removing only the container's optional separator.
    let content = crate::wrap::BlockquotePrefix::parse(line)
        .and_then(|prefix| prefix.raw_prefix().rfind('>'))
        .map_or(line, |marker| {
            let rest = &line[marker + 1..];
            rest.strip_prefix(' ')
                .or_else(|| rest.strip_prefix('\t'))
                .unwrap_or(rest)
        });
    let indented = content.starts_with("    ") || content.starts_with('\t');
    if indented && !fences.in_fence_for_line(line) {
        return true;
    }
    // The shared capture API deliberately accepts arbitrary info text. Only
    // this persistent opener admission must reject an inline backtick span.
    if !fences.in_fence_for_line(line)
        && crate::wrap::is_fence(line)
            .is_some_and(|(_, marker, info)| marker.starts_with('`') && info.contains('`'))
    {
        return false;
    }
    let observation = fences.observe_source_line(line);
    observation.is_fence_marker || observation.is_in_fence
}
