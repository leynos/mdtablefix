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
        match tracker.observe(line) {
            LiteralLine::Opener => ranges.push(index..index + 1),
            LiteralLine::Raw => {
                if let Some(last) = ranges.last_mut() {
                    last.end += 1;
                }
            }
            LiteralLine::Markdown | LiteralLine::Fence => {}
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
        let Some((container, _)) = lines.get(range.start).and_then(|line| line.split_once('<'))
        else {
            return lines.to_vec();
        };
        let marker = format!("!--{prefix}raw-{}-->", range.start);
        pending = range.end;
        regions.insert(marker.clone(), range);
        masked.push(format!("{container}<{marker}"));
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
        if !line.contains(prefix) {
            restored.push(line);
            continue;
        }
        let Some((container, marker)) = line.split_once('<') else {
            return lines.to_vec();
        };
        let Some(region) = regions.remove(marker).and_then(|range| lines.get(range)) else {
            return lines.to_vec();
        };
        let Some((opener, body)) = region.split_first() else {
            return lines.to_vec();
        };
        let Some((_, tag)) = opener.split_once('<') else {
            return lines.to_vec();
        };
        restored.push(format!("{container}<{tag}"));
        restored.extend_from_slice(body);
    }
    if regions.is_empty() {
        restored
    } else {
        lines.to_vec()
    }
}
