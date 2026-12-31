//! Rendering of report lines, summaries, and unified diffs.

use std::io;

use camino::Utf8Path;
use similar::{Algorithm, TextDiff};

use super::delta::LineDelta;

/// Escapes a filename for a line-oriented report or terminal message.
///
/// Backslashes, line feeds, carriage returns and tabs become `\\`, `\n`,
/// `\r` and `\t`. Other Unicode controls, line and paragraph separators,
/// and bidirectional controls use `\u{hex}`.
/// Doubling each literal backslash distinguishes the two characters `\n`
/// from an actual line feed. Ordinary filenames are unchanged.
///
/// # Examples
///
/// ```
/// use mdtablefix::report::escape_filename;
///
/// assert_eq!(
///     escape_filename("docs/a\\nb.md"),
///     "docs/a\\\\nb.md",
///     "a literal backslash must be escaped before the filename is printed"
/// );
/// ```
#[must_use]
pub fn escape_filename(filename: &str) -> String {
    let mut escaped = String::with_capacity(filename.len());
    for character in filename.chars() {
        match character {
            '\\' => escaped.push_str("\\\\"),
            '\n' => escaped.push_str("\\n"),
            '\r' => escaped.push_str("\\r"),
            '\t' => escaped.push_str("\\t"),
            character if is_filename_display_control(character) => {
                escaped.push_str(&character.escape_unicode().to_string());
            }
            character => escaped.push(character),
        }
    }
    escaped
}

/// Renders a native path without silently replacing invalid Unicode.
///
/// Valid text uses [`escape_filename`]. Invalid Unix bytes use `\xhh`,
/// and unpaired Windows surrogates use `\whhhh`.
///
/// # Examples
///
/// ```
/// use std::path::Path;
///
/// use mdtablefix::report::escape_path;
///
/// assert_eq!(
///     escape_path(Path::new("a\nb")),
///     "a\\nb",
///     "escape a line feed"
/// );
/// ```
#[must_use]
pub fn escape_path(path: &std::path::Path) -> String {
    if let Some(text) = path.to_str() {
        return escape_filename(text);
    }
    escape_native(path.as_os_str())
}

/// Preserve invalid bytes alongside valid text, e.g. byte FF becomes `\xff`.
#[cfg(not(windows))]
fn escape_native(name: &std::ffi::OsStr) -> String {
    let mut result = String::new();
    for chunk in name.as_encoded_bytes().utf8_chunks() {
        result.push_str(&escape_filename(chunk.valid()));
        for byte in chunk.invalid() {
            let escaped = format!("\\x{byte:02x}");
            result.push_str(&escaped);
        }
    }
    result
}

/// Preserve unpaired UTF-16 code units, e.g. D800 becomes `\wd800`.
#[cfg(windows)]
fn escape_native(name: &std::ffi::OsStr) -> String {
    use std::os::windows::ffi::OsStrExt;

    let mut result = String::new();
    for unit in char::decode_utf16(name.encode_wide()) {
        match unit {
            Ok(character) => result.push_str(&escape_filename(character.encode_utf8(&mut [0; 4]))),
            Err(error) => {
                let escaped = format!("\\w{:04x}", error.unpaired_surrogate());
                result.push_str(&escaped);
            }
        }
    }
    result
}

/// Characters that can split a report record or alter terminal presentation.
fn is_filename_display_control(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

/// Renders one report line, for example `docs/a.md +12 -8`.
///
/// The filename uses [`escape_filename`] so each path stays inside one report
/// record. Consumers parse by taking the final two whitespace-separated fields
/// as the counts and everything before them as the encoded path.
///
/// # Examples
///
/// ```
/// use camino::Utf8Path;
/// use mdtablefix::report::{LineDelta, render_report_line};
///
/// let delta = LineDelta::between("|A|B|\n", "| A | B |\n");
/// assert_eq!(
///     render_report_line(Utf8Path::new("docs/a.md"), delta),
///     "docs/a.md +1 -1"
/// );
/// ```
#[must_use]
pub fn render_report_line(display_path: &Utf8Path, delta: LineDelta) -> String {
    format!(
        "{} +{} -{}",
        escape_filename(display_path.as_str()),
        delta.insertions(),
        delta.deletions()
    )
}

/// Renders the human summary, for example
/// `2 files would be reformatted, 1 file left unchanged.`
///
/// Clauses are elided at zero and use singular or plural forms as
/// appropriate. When all three counts are zero the result is
/// `No files were analysed.`. This goes to standard error so that standard
/// output stays a machine contract.
///
/// # Examples
///
/// ```
/// use mdtablefix::report::render_summary;
///
/// assert_eq!(render_summary(0, 0, 0), "No files were analysed.");
/// assert_eq!(render_summary(1, 0, 0), "1 file would be reformatted.");
/// assert_eq!(
///     render_summary(2, 1, 0),
///     "2 files would be reformatted, 1 file left unchanged."
/// );
/// ```
#[must_use]
pub fn render_summary(changed: usize, unchanged: usize, errored: usize) -> String {
    let clauses: Vec<String> = [
        (changed, "would be reformatted"),
        (unchanged, "left unchanged"),
        (errored, "could not be read"),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, verb)| format!("{} {verb}", file_count(count)))
    .collect();

    if clauses.is_empty() {
        String::from("No files were analysed.")
    } else {
        format!("{}.", clauses.join(", "))
    }
}

/// Renders a file count with its noun, so each clause reads as English.
fn file_count(count: usize) -> String {
    if count == 1 {
        String::from("1 file")
    } else {
        format!("{count} files")
    }
}

/// Configuration for unified-diff rendering.
///
/// # Examples
///
/// ```
/// use mdtablefix::report::DiffOptions;
///
/// let options = DiffOptions {
///     context_radius: 3,
///     patience_threshold: 1000,
/// };
/// assert_eq!(options.context_radius, 3);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct DiffOptions {
    /// Lines of context around each hunk. Always three.
    pub context_radius: usize,
    /// Above this many lines on either side, switch from Myers to Patience so
    /// the cost stays bounded without a wall-clock cut-off.
    pub patience_threshold: usize,
}

/// Streams a unified diff for `display_path` into `out`.
///
/// Headers name the encoded `display_path` on both sides with directory
/// separators normalized to `/`, and carry no timestamps, so output is
/// deterministic and snapshot-stable. The `\ No newline at end of file`
/// marker is retained; it can only ever appear on the `-` side, because the
/// formatter always emits a trailing terminator. Output is never colourized.
///
/// # Errors
///
/// Returns an error if `out` fails.
///
/// # Examples
///
/// ```
/// use camino::Utf8Path;
/// use mdtablefix::report::{DiffOptions, write_unified_diff};
///
/// let options = DiffOptions {
///     context_radius: 3,
///     patience_threshold: 1000,
/// };
/// let mut out = Vec::new();
/// write_unified_diff(
///     &mut out,
///     Utf8Path::new("ragged.md"),
///     "|A|B|\n",
///     "| A | B |\n",
///     options,
/// )
/// .expect("writing to a Vec cannot fail");
/// assert_eq!(
///     String::from_utf8(out).expect("diff is UTF-8"),
///     "--- ragged.md\n+++ ragged.md\n@@ -1 +1 @@\n-|A|B|\n+| A | B |\n"
/// );
/// ```
pub fn write_unified_diff(
    out: &mut impl io::Write,
    display_path: &Utf8Path,
    original: &str,
    formatted: &str,
    options: DiffOptions,
) -> io::Result<()> {
    let longest = line_count(original).max(line_count(formatted));
    let algorithm = if longest > options.patience_threshold {
        Algorithm::Patience
    } else {
        Algorithm::Myers
    };
    // A Unix backslash is filename data. Only a native Windows separator
    // should become a slash before the header is escaped.
    #[cfg(windows)]
    let header = escape_filename(&display_path.as_str().replace('\\', "/"));
    #[cfg(not(windows))]
    let header = escape_filename(display_path.as_str());
    let diff = TextDiff::configure()
        .algorithm(algorithm)
        .diff_lines(original, formatted);
    let mut unified = diff.unified_diff();
    unified
        .context_radius(options.context_radius)
        .header(&header, &header);

    unified.to_writer(out)
}

/// Counts the lines the diff tokenizer will see in `text`.
///
/// Every `\n`, every `\r\n`, and every lone `\r` ends a line, and a non-empty
/// unterminated tail is one more. This differs from [`str::lines`] on a lone
/// carriage return, and the threshold has to be measured against the lines the
/// renderer actually produces.
fn line_count(text: &str) -> usize {
    let mut lines = 0;
    let mut unterminated = false;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\n' => {
                lines += 1;
                unterminated = false;
            }
            '\r' => {
                if characters.peek() == Some(&'\n') {
                    characters.next();
                }
                lines += 1;
                unterminated = false;
            }
            _ => unterminated = true,
        }
    }
    lines + usize::from(unterminated)
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
