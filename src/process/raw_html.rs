//! Keep raw HTML out of Markdown transforms without splitting the document.

use std::collections::HashMap;

use super::table_line_protection::unused_placeholder_prefix;
use crate::wrap::{LiteralLine, LiteralTracker};

/// Hide each contiguous raw region behind a standalone, self-closing comment.
/// For example, a delimiter row inside a pre block never reaches table parsing.
pub(super) fn preserve(
    lines: &[String],
    transform: impl FnOnce(&[String]) -> Vec<String>,
) -> Vec<String> {
    let mut tracker = LiteralTracker::default();
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if tracker.observe(line) == LiteralLine::Raw {
            if let Some(last) = ranges.last_mut().filter(|last| last.end == index) {
                last.end += 1;
            } else {
                ranges.push(index..index + 1);
            }
        }
    }
    if ranges.is_empty() {
        return transform(lines);
    }
    let prefix = unused_placeholder_prefix(lines);
    let mut regions = HashMap::new();
    let mut masked = Vec::new();
    let mut pending = 0;
    for range in ranges {
        masked.extend(lines.iter().take(range.start).skip(pending).cloned());
        let marker = format!("<!--{prefix}raw-{}-->", range.start);
        pending = range.end;
        regions.insert(marker.clone(), range);
        masked.push(marker);
    }
    masked.extend(lines.iter().skip(pending).cloned());
    restore(lines, transform(&masked), regions, &prefix)
}

/// Discard an ambiguous transformation if a marker was lost or changed.
fn restore(
    lines: &[String],
    transformed: Vec<String>,
    mut regions: HashMap<String, std::ops::Range<usize>>,
    prefix: &str,
) -> Vec<String> {
    let mut restored = Vec::with_capacity(lines.len());
    for line in transformed {
        if let Some(range) = regions.remove(&line) {
            let Some(region) = lines.get(range) else {
                return lines.to_vec();
            };
            restored.extend_from_slice(region);
        } else if line.contains(prefix) {
            // A transform changed or duplicated a marker. Never leak it.
            return lines.to_vec();
        } else {
            restored.push(line);
        }
    }
    if regions.is_empty() {
        restored
    } else {
        lines.to_vec()
    }
}
