//! Integration tests for text wrapping behaviour in Markdown content.
//!
//! This module validates the wrapping functionality of the `mdtablefix` tool,
//! grouped by feature for clarity.

use mdtablefix::process_stream;

#[macro_use]
#[path = "../common/mod.rs"]
mod common;

mod blockquote_properties;
mod blockquote_snapshots;
mod blockquotes;
mod checklist_code_spans;
mod cli;
mod cli_files;
mod cli_issue_329_property;
#[path = "../support/cli_stdin.rs"]
mod cli_stdin;
mod code_span_reflow;
mod continuation_observation;
mod date_snapshots;
mod fence_behaviour;
mod footnotes;
mod hard_line_breaks;
mod inline_code_suffix_snapshots;
mod link_ref_snapshots;
mod link_reference_definitions;
mod links;
mod lists;
mod paragraphs;
mod spanning_code_spans;
mod tokenize_markdown;
#[path = "../support/wrap_assertions.rs"]
mod wrap_assertions;
