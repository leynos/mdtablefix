//! The command line, and the formatting pipeline its options select.
//!
//! Everything here that touches a document is pure: arguments are parsed, the
//! options are resolved into `Options`, and a document's lines are formatted.
//! Nothing here reads a document input or writes an output, which is what lets
//! the binary's two boundaries — a file and standard input — share one pipeline
//! without sharing an I/O policy.
//!
//! Declared only from `src/main.rs`, so this module belongs to the binary and
//! `src/lib.rs` does not name it: nothing here adds public API. It depends on
//! `crate::driver` for [`Mode`], on `crate::select` for the extension parser
//! `--md-exts` is validated by, and on the library's `Options` through the
//! [`FormatOpts`] conversion, and nothing depends on it but the binary's
//! composition root. It lives in its own file because `src/main.rs` is capped
//! at 400 lines, not because the command line is a layer: it is the outermost
//! adapter, and the mode it names is passed inward unchanged.

use std::{borrow::Cow, path::PathBuf};

use clap::{CommandFactory, FromArgMatches, Parser, error::ErrorKind, parser::ValueSource};
use mdtablefix::{
    format_breaks,
    io::SourceDocument,
    process::{process_stream_inner, process_with_frontmatter},
};

use crate::{
    driver::Mode,
    select::extensions::{ExtensionFilter, parse_extension},
};

mod format_options;

pub use self::format_options::FormatOpts;
use self::format_options::{HIDE_SWITCH_DEFAULT, SWITCH_VALUE};

/// Parsed command-line request before it is mapped to a formatting mode.
///
/// The mutually exclusive input and output groups keep selection, reporting,
/// and writes from combining into an ambiguous filesystem operation.
#[derive(Parser)]
#[command(
    version,
    about = "Reflow broken markdown tables",
    long_about = None
)]
#[command(group(
    clap::ArgGroup::new("inputs").args(["files", "git"]).multiple(false)
))]
#[command(group(clap::ArgGroup::new("mode").multiple(false).requires("inputs")))]
#[expect(
    clippy::struct_excessive_bools,
    reason = "CLI exposes independent flags via separate switches"
)]
pub struct Cli {
    /// Rewrite files in place
    #[arg(long = "in-place", group = "mode")]
    in_place: bool,
    /// Report which files would be reformatted, and by how many lines
    #[arg(long = "check", group = "mode")]
    check: bool,
    /// Print a unified diff for each file that would be reformatted
    #[arg(long = "diff", group = "mode")]
    diff: bool,
    /// Print the selected paths and exit, without reading or writing them
    #[arg(long = "list-files", group = "mode")]
    list_files: bool,
    /// Select Markdown files tracked by Git beneath the current directory
    #[arg(
        long = "git",
        value_name = SWITCH_VALUE,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        hide_default_value = HIDE_SWITCH_DEFAULT,
    )]
    git: bool,
    /// Also select untracked files that Git does not ignore
    #[arg(
        long = "include-untracked",
        value_name = SWITCH_VALUE,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        hide_default_value = HIDE_SWITCH_DEFAULT,
    )]
    include_untracked: bool,
    /// File extensions to select under `--git`
    // One `default_value` rather than `default_values`, so `--help` renders the
    // default in the same comma-separated form the flag accepts:
    // `default_values` is shown space-joined, which reads as one extension with
    // spaces in it. `value_delimiter` splits this apart again, so the filter
    // built from it holds the same three extensions either way, and the value
    // source is `DefaultValue` in both spellings.
    #[arg(
        long = "md-exts",
        value_name = "EXT",
        value_delimiter = ',',
        default_value = "md,mdc,markdown",
        value_parser = parse_extension,
    )]
    md_exts: Vec<String>,
    /// Rewrite files containing conflict markers during a merge or rebase
    #[arg(
        long = "allow-conflicted",
        value_name = SWITCH_VALUE,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        hide_default_value = HIDE_SWITCH_DEFAULT,
    )]
    allow_conflicted: bool,
    /// Content transformations applied after an input has been selected.
    #[command(flatten)]
    pub opts: FormatOpts,
    /// Markdown files to fix
    pub files: Vec<PathBuf>,
}

/// The flags that only make sense with `--git`, each paired with whether the
/// user typed it.
///
/// Every one is judged by its [`ValueSource`] rather than by its value, because
/// a resolved `false` cannot tell the two ways of meaning it apart. `--md-exts`
/// is the clearest case, since its default means it always carries a value: a
/// user who typed `--md-exts md` is asking for `--git`, and a user who typed
/// nothing is not. The optional `=<BOOL>` value makes the same distinction for
/// the switches: `--include-untracked=false` names the flag as surely as the
/// bare form does, so it is judged the same way, and only `CommandLine` counts
/// as naming it.
fn git_only_flags(matches: &clap::ArgMatches) -> [(&'static str, bool); 4] {
    [
        (
            "--include-untracked",
            is_typed(matches, "include_untracked"),
        ),
        ("--allow-conflicted", is_typed(matches, "allow_conflicted")),
        ("--list-files", is_typed(matches, "list_files")),
        ("--md-exts", is_typed(matches, "md_exts")),
    ]
}

/// Whether `id` was supplied on the command line rather than defaulted.
///
/// Shared with [`crate::config`], which uses it to decide which settings the
/// command line contributes: a defaulted value states nothing there either.
pub(crate) fn is_typed(matches: &clap::ArgMatches, id: &str) -> bool {
    matches.value_source(id) == Some(ValueSource::CommandLine)
}

/// The name of the mode flag the user typed, if any.
///
/// Reported by the flag rather than by [`Mode`], because the diagnostic tells a
/// user which word to remove or supplement, and `--check` is the word they
/// typed.
fn typed_mode_flag(cli: &Cli) -> Option<&'static str> {
    [
        ("--in-place", cli.in_place),
        ("--check", cli.check),
        ("--diff", cli.diff),
        ("--list-files", cli.list_files),
    ]
    .into_iter()
    .find_map(|(name, typed)| typed.then_some(name))
}

/// Whether nothing names what the run should act on.
///
/// A mode flag has to have an input, and the mode group's `requires("inputs")`
/// is satisfied by *typing* `--git` — even `--git=false`, which states that no
/// Git selection is wanted. So the input is judged here, from the parsed
/// value, rather than by the group. Keeping the tests together lets the
/// diagnostic read as one sentence: it is only raised when a mode was typed
/// *and* there is nothing for it to act on.
fn has_no_input(cli: &Cli) -> bool { cli.files.is_empty() && !cli.git }

impl Cli {
    /// Parses and enforces the dependencies `clap` cannot express here.
    ///
    /// `requires = "git"` is not dependable for a flag that takes no value: on
    /// clap 4.6.6, with `git` in the `inputs` group and `files` a positional
    /// `Vec`, `--list-files a.md` is silently accepted with no `--git` in
    /// sight. So each dependency is checked after parsing, and reported as a
    /// clap error, which keeps the exit status at 2 and the usage footer.
    ///
    /// A mode flag also needs an input of its own. The `mode` group's
    /// `requires("inputs")` is satisfied by *typing* `--git`, but typing
    /// `--git=false` states that no Git selection is wanted, so `--check
    /// --git=false` with no path would reach standard input and, printing
    /// rather than reporting, exit 0. Before the optional `=<BOOL>` value that
    /// state could not be expressed, which is why the group alone was enough.
    ///
    /// The matches are returned beside the parsed request because they are the
    /// only record of where each value came from, and configuration needs that
    /// provenance to tell a typed flag from a defaulted one. See
    /// `crate::config::Settings::resolve`.
    ///
    /// # Panics
    ///
    /// Terminates the process on a parse error, exactly as [`Cli::parse`] does:
    /// that is clap's contract for a command-line tool.
    pub fn parse_validated() -> (Self, clap::ArgMatches) {
        let matches = Self::command().get_matches();
        let cli = Self::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
        for (name, typed) in git_only_flags(&matches) {
            if typed && !cli.git {
                Self::command()
                    .error(
                        ErrorKind::MissingRequiredArgument,
                        format!("{name} requires --git"),
                    )
                    .exit();
            }
        }

        if let Some(flag) = typed_mode_flag(&cli)
            && has_no_input(&cli)
        {
            Self::command()
                .error(
                    ErrorKind::MissingRequiredArgument,
                    format!("{flag} requires --git or at least one file"),
                )
                .exit();
        }

        (cli, matches)
    }

    /// The mode the flags select.
    ///
    /// The `mode` argument group already guarantees that at most one flag is
    /// set, so these branches cannot disagree with the parser: they only name
    /// the decision it made. That a mode flag also has a usable input is not
    /// the group's to say — `requires("inputs")` accepts any typed `--git`,
    /// including `--git=false` — and is enforced in
    /// [`Cli::parse_validated`] instead.
    #[must_use]
    pub fn mode(&self) -> Mode {
        if self.in_place {
            Mode::InPlace
        } else if self.check {
            Mode::Check
        } else if self.diff {
            Mode::Diff
        } else if self.list_files {
            Mode::ListFiles
        } else {
            Mode::Print
        }
    }

    /// Whether the selection is the files Git reports.
    pub fn selects_from_git(&self) -> bool { self.git }

    /// Whether the selection also holds untracked files.
    pub fn includes_untracked(&self) -> bool { self.include_untracked }

    /// Whether conflicted files may be rewritten anyway.
    pub fn allows_conflicted(&self) -> bool { self.allow_conflicted }

    /// The extensions the selection keeps.
    ///
    /// Each value has already been through the parser `--md-exts` declares, so
    /// this only has to fold them into the set that holds them.
    pub fn extensions(&self) -> ExtensionFilter { self.md_exts.iter().cloned().collect() }
}

/// Runs every selected transformation over `lines`.
fn process_lines(lines: &[String], opts: FormatOpts) -> Vec<String> {
    process_with_frontmatter(lines, |body| {
        let mut out = process_stream_inner(body, opts.into());
        if opts.breaks {
            tracing::debug!(composition_stage = "format_breaks", "pipeline stage");
            out = format_breaks(&out)
                .into_iter()
                .map(Cow::into_owned)
                .collect();
        }
        out
    })
}

/// Formats `content` into output lines, leaving the terminator to the caller.
///
/// This is the pure half of both command boundaries: it neither reads an input
/// nor selects a line ending, so each boundary parses its document, reports the
/// decision, and only then renders these lines with the style it chose.
pub fn format_lines(content: &str, opts: FormatOpts) -> Vec<String> {
    let lines: Vec<String> = content.lines().map(str::to_string).collect();
    process_lines(&lines, opts)
}

/// The formatting closure every mode shares.
///
/// Built once and passed by reference, so the modes cannot diverge: this is
/// the same function a reporting mode assesses and `--in-place` writes.
pub fn formatting_closure(opts: FormatOpts) -> impl Fn(&SourceDocument<'_>) -> String + Sync {
    move |document| document.render(&format_lines(document.body(), opts))
}

#[cfg(test)]
#[path = "command/composition_order_tests.rs"]
mod composition_order_tests;
