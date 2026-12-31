//! Tests for what resolution does with a configuration source it cannot use.
//!
//! Every case here drives the same env-source seam as the precedence table in
//! [`super::config_tests`], and none of them touches the process environment.
//! They are split from that module because the table is about *which* layer
//! wins and these are about what a source may and may not carry — the failure
//! vocabulary, plus the one setting configuration is refused — a different
//! contract, and one that would otherwise grow the table's file past the line
//! limit.

use std::path::PathBuf;

use super::{
    ConfigError,
    test_support::{Fixture, Scope, resolve},
};

/// A selected file the `extends` refusal must not reject still loads.
///
/// These are the positive controls for the refusal, and each rules out a
/// different over-eager implementation. A refusal that fired on every selected
/// file fails the plain case; one that searched the text rather than the parsed
/// table fails the comment case; one that matched the key at any depth fails
/// the nested case; and one that rejected an unrecognized key fails the unknown
/// case, which is what a newer version's file would carry. Every file here
/// states `wrap = true` at the top level, so a load that silently applied
/// nothing would fail too.
#[rstest::rstest]
#[case::plain("wrap = true\n")]
#[case::comment("# this file does not use extends\nwrap = true\n")]
#[case::nested("wrap = true\n[section]\nextends = \"base.toml\"\n")]
#[case::unknown_key("unknown = 1\nwrap = true\n")]
fn a_selected_file_without_a_declaration_still_loads(#[case] contents: &'static str) {
    let fixture = Fixture::new();
    let environment = fixture.selecting(contents);

    let settings = resolve(&["mdtablefix"], &environment).expect("the file is not refused");

    assert!(settings.opts.wrap);
}

/// A selected file the merge cannot use is reported, not silently skipped.
///
/// Two shapes, both reaching the same `ConfigError::Merge`: TOML that does not
/// parse, and a value whose type the schema cannot accept. A file is selected
/// rather than discovered in both cases, so the failure is the file's own
/// rather than a promotion of a withheld automatic-candidate error.
#[rstest::rstest]
#[case::malformed("wrap = \n", "cannot resolve configuration")]
#[case::wrong_type("wrap = \"notabool\"\n", "expected a boolean")]
fn a_selected_file_that_cannot_be_merged_is_an_error(
    #[case] contents: &'static str,
    #[case] fragment: &'static str,
) {
    let fixture = Fixture::new();
    let environment = fixture.selecting(contents);

    let error = resolve(&["mdtablefix"], &environment).expect_err("the file cannot be merged");

    assert!(error.to_string().contains(fragment), "{error}");
}

/// A malformed discovered file is reported even when another scope loaded.
///
/// The framework classifies an automatic candidate as *optional*, and withholds
/// an optional failure whenever any scope loaded — so a broken project file
/// beside a valid user file would otherwise leave the run to proceed on the
/// user settings alone. Formatting with a rule set the user did not ask for is
/// the destructive surprise the adoption exists to prevent, so the withheld
/// error is promoted. This is the regression guard for that promotion.
///
/// The user file is written first and the system file second, so the user scope
/// is the one that loaded: a promotion that only fired for the last scope
/// walked would fail here.
#[test]
fn a_malformed_discovered_file_is_reported_beside_a_valid_one() {
    let fixture = Fixture::new();
    fixture.place(Scope::User, "ellipsis = true\n");
    fixture.place(Scope::System, "wrap = \n");

    let error = resolve(&["mdtablefix"], &fixture.environment())
        .expect_err("the malformed discovery candidate is reported");

    let rendered = error.to_string();
    assert!(
        rendered.contains("cannot resolve configuration"),
        "{rendered}"
    );
    assert!(rendered.contains("TOML parse error"), "{rendered}");
}

/// An absent discovered candidate contributes nothing, however many load.
///
/// The counterpart to the promotion above: the framework reports *no* error for
/// a location that holds no file, so promoting the withheld ones must not turn
/// a normal search into a failure. Without this case an over-eager promotion
/// would look like a correct one.
#[test]
fn an_absent_discovered_candidate_is_not_an_error() {
    let fixture = Fixture::new();
    fixture.place(Scope::User, "ellipsis = true\n");

    let settings = resolve(&["mdtablefix"], &fixture.environment()).expect("the search is quiet");

    assert!(settings.opts.ellipsis);
}

/// A configured extension list this tool cannot use names the key it came from.
///
/// A configured list did not pass through clap's `value_parser`, so this is the
/// only place the user learns which setting to fix; the key appears in both the
/// variant and the rendered message. Two entries are reachable from a file and
/// not from the command line, which is why the checks live here:
///
/// - a member the parser rejects, which the typed `--md-exts` would have refused at parse time; and
/// - an empty list, which is valid TOML whose every member (there are none) parses, so only an
///   explicit length check catches it. Left alone it would build an empty filter and a `--git` run
///   would report a selection of nothing — a result the user could not explain from the file they
///   wrote, and one they would more likely read as "no files need changing" than as a mistake.
///   `--md-exts` takes at least one value, so the command line cannot reach the state.
#[rstest::rstest]
#[case::unparseable(
    "md_exts = [\"a.b\"]\n",
    "invalid configuration value for md_exts: extension \"a.b\" contains a dot"
)]
#[case::empty(
    "md_exts = []\n",
    "invalid configuration value for md_exts: the extension list must name at least one extension"
)]
fn a_configured_extension_list_names_the_key_it_came_from(
    #[case] contents: &'static str,
    #[case] message: &'static str,
) {
    let fixture = Fixture::new();
    let environment = fixture.selecting(contents);

    let error = resolve(&["mdtablefix"], &environment).expect_err("the list is unusable");

    assert!(
        matches!(&error, ConfigError::InvalidValue { key, .. } if key == "md_exts"),
        "{error:?}"
    );
    assert_eq!(error.to_string(), message);
}

/// A file and the environment cannot turn off the conflict guard.
///
/// `allow_conflicted` is the one setting the schema deliberately omits; see
/// [`schema::CONFIGURED_ARGUMENTS`](super::schema::CONFIGURED_ARGUMENTS). A
/// committed `.mdtablefix.toml` that switched it on would let an
/// `--git --in-place` run rewrite text across unresolved conflict markers in a
/// tree the user only checked out, so both non-command-line layers are checked
/// here and neither may reach it.
///
/// The flag itself still works, which is what makes this a narrowing rather
/// than a loss: the last case types it and expects it to be honoured. It lives
/// here rather than beside the precedence table because it is the same claim
/// as the refusals above — a source the run reads, and a key it may not carry.
#[rstest::rstest]
#[case::file("allow_conflicted = true\n", None, false)]
#[case::environment(
    "",
    Some(("MDTABLEFIX_ALLOW_CONFLICTED", "true")),
    false
)]
#[case::command_line("", None, true)]
fn only_the_command_line_can_allow_a_conflicted_rewrite(
    #[case] contents: &'static str,
    #[case] variable: Option<(&'static str, &'static str)>,
    #[case] expected: bool,
) {
    let fixture = Fixture::new();
    let mut environment = fixture.environment();
    if !contents.is_empty() {
        environment.insert(
            "MDTABLEFIX_CONFIG_PATH",
            fixture.place(Scope::Selected, contents),
        );
    }
    if let Some((name, value)) = variable {
        environment.insert(name, value);
    }

    let argv = if expected {
        vec!["mdtablefix", "--allow-conflicted"]
    } else {
        vec!["mdtablefix"]
    };

    let settings = resolve(&argv, &environment).expect("the layers resolve");

    assert_eq!(settings.allow_conflicted, expected);
}

/// An empty selector value is unset, so automatic discovery still runs.
#[test]
fn an_empty_selector_value_leaves_discovery_in_charge() {
    let fixture = Fixture::new();
    let mut environment = fixture.environment();
    fixture.place(Scope::User, "wrap = true\n");
    environment.insert("MDTABLEFIX_CONFIG_PATH", "");

    let settings = resolve(&["mdtablefix"], &environment).expect("the file is discovered");

    assert!(settings.opts.wrap);
}

/// A positional path outranks a configured `git` selection.
///
/// The user's own statement of what to act on cannot be overridden by a file:
/// a configured `git = true` beside a typed path would otherwise silently
/// reformat a tree the user did not name.
#[test]
fn a_positional_path_outranks_a_configured_git_selection() {
    let fixture = Fixture::new();
    let environment = fixture.selecting("git = true\n");

    let settings = resolve(&["mdtablefix", "notes.md"], &environment).expect("the layers resolve");

    assert!(!settings.git);
    assert_eq!(settings.files, vec![PathBuf::from("notes.md")]);
}

/// Resolution reports one bounded outcome within its own span.
///
/// The span is what makes configuration resolution visible at all: without it
/// a slow or failing load is indistinguishable from any other startup cost.
/// The event is asserted rather than the span name because `traced_test`
/// exposes captured events, and the pair is what a subscriber actually sees.
///
/// The field is a category, not a value. A configuration file may hold
/// anything, and a diagnostic that echoed it would defeat the reason
/// `config_extends` refuses `extends` in the first place.
#[test]
#[test_macros::traced_test]
fn resolution_reports_its_outcome_as_a_bounded_category() {
    let fixture = Fixture::new();
    let environment = fixture.environment();

    resolve(&["mdtablefix"], &environment).expect("the defaults resolve");

    assert!(
        logs_contain("configuration resolution finished"),
        "resolution must report that it finished"
    );
    // Quoted, as the fmt subscriber renders a `&str` field. Asserting the
    // unquoted form would pass only if the field held a bare identifier.
    assert!(logs_contain("outcome=\"ok\""), "the outcome is a category");
}

#[test]
fn configuration_refusals_escape_the_selected_name() {
    let path = PathBuf::from("config\n\u{61c}.toml");
    for error in [
        ConfigError::UnsupportedExtends { path: path.clone() },
        ConfigError::UnsafeSymlink { path },
    ] {
        assert!(
            error.to_string().contains(r"config\n\u{61c}.toml"),
            "the diagnostic must encode the path: {error:?}"
        );
    }
}

/// Aggregation must preserve both native paths and the loader's error order.
#[cfg(unix)]
#[test]
fn aggregated_file_errors_preserve_native_names() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt};

    use ortho_config::OrthoError;

    let errors = [b"a\xff".as_slice(), b"b\n"].map(|name| OrthoError::File {
        path: PathBuf::from(OsStr::from_bytes(name)),
        source: Box::new(std::io::Error::other("unreadable")),
    });
    let error = ConfigError::Merge(OrthoError::aggregate(errors).into());

    assert_eq!(
        error.to_string(),
        concat!(
            "cannot resolve configuration: multiple configuration errors:\n",
            "1: Configuration file error in 'a\\xff': unreadable\n",
            "2: Configuration file error in 'b\\n': unreadable"
        ),
        "each file must keep its own escaped name and explanation"
    );
}
