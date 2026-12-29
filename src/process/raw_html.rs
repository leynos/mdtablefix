//! Keep raw HTML out of Markdown transforms without splitting the document.

use std::collections::HashMap;

use super::table_line_protection::unused_placeholder_prefix;
use crate::{
    classify::{list_content_indent, structural_content_indent},
    wrap::{LiteralLine, LiteralTracker},
};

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
        let Some((original, tag)) = opener.split_once('<') else {
            return lines.to_vec();
        };
        restored.push(format!("{container}<{tag}"));
        restore_body(&mut restored, original, container, body);
    }
    if regions.is_empty() {
        restored
    } else {
        lines.to_vec()
    }
}

/// Rebase only the structural indentation of a renumbered item's body.
/// For example, replacing `9.` with `10.` moves a three-space body right once.
fn restore_body(out: &mut Vec<String>, original: &str, container: &str, body: &[String]) {
    if original == container {
        out.extend_from_slice(body);
        return;
    }
    let before = list_content_indent(original, structural_content_indent(original, original));
    let after = list_content_indent(container, structural_content_indent(container, container));
    if before == after {
        out.extend_from_slice(body);
        return;
    }
    for line in body {
        if let Some((overhang, payload)) = split_item_indent(line, before) {
            out.push(format!("{}{payload}", " ".repeat(after + overhang)));
        } else {
            out.push(line.clone());
        }
    }
}

/// Split at the first tab stop or space that reaches the item's content column.
/// For example, two tabs at column three leave one space and one literal tab.
fn split_item_indent(line: &str, required: usize) -> Option<(usize, &str)> {
    if line.trim().is_empty() {
        return None;
    }
    let mut column = 0;
    for (offset, byte) in line.bytes().enumerate() {
        match byte {
            b' ' => column += 1,
            b'\t' => column += 4 - column % 4,
            _ => return None,
        }
        if column >= required {
            return Some((column - required, line.get(offset + 1..)?));
        }
    }
    None
}
