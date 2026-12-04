//! Tests for the environment and selector behaviours the migration changed.
//!
//! The schema is flat, so nested environment keys are unknown configuration
//! rather than settings: two siblings under one parent must resolve quietly,
//! while a parent set as both a scalar and an object is a conflict the
//! provider reports instead of resolving by enumeration order.
//!
//! The selector cases pin the fail-closed rule: a selected file that cannot
//! load is fatal even when a valid automatic candidate would have supplied
//! settings. Every case drives the shared fixture's injected environment, so
//! nothing here reads or mutates the process environment.

use super::{
    ConfigError,
    test_support::{Fixture, Scope, resolve},
};

/// Two children under one unknown parent are merged and then ignored.
///
/// The provider deep-merges sibling keys. With a flat schema the merged object
/// is unknown configuration, which serde skips, so the resolved settings match
/// a run without the variables. That comparison is the non-vacuity check: a
/// provider that failed to merge, or a resolver that treated the object as a
/// setting, would change at least one field.
#[test]
fn nested_environment_siblings_leave_the_settings_unchanged() {
    let fixture = Fixture::new();
    let bare = resolve(&["mdtablefix"], &fixture.environment()).expect("the defaults resolve");
    let mut environment = fixture.environment();
    environment.insert("MDTABLEFIX_UNKNOWN__ALPHA", "1");
    environment.insert("MDTABLEFIX_UNKNOWN__BETA", "2");

    let settings = resolve(&["mdtablefix"], &environment).expect("unknown keys are ignored");

    assert_eq!(
        settings, bare,
        "the unknown nested object must not change any setting"
    );
}

/// A parent set as both a scalar and an object is reported, not resolved.
///
/// The scalar resolves first, which proves the fixture reaches the provider;
/// adding a child under the same key then makes the two layers' shapes
/// overlap, which the provider reports with the dotted key path. Accepting
/// either value silently would make the result depend on enumeration order.
#[test]
fn a_scalar_and_object_environment_conflict_is_reported() {
    let fixture = Fixture::new();
    let mut environment = fixture.environment();
    environment.insert("MDTABLEFIX_WRAP", "true");
    let resolved = resolve(&["mdtablefix"], &environment).expect("the scalar resolves");
    assert!(
        resolved.opts.wrap,
        "the scalar must apply before the conflict"
    );

    environment.insert("MDTABLEFIX_WRAP__INNER", "true");
    let error = resolve(&["mdtablefix"], &environment).expect_err("the pair conflicts");

    assert!(
        matches!(&error, ConfigError::Merge(_)),
        "the conflict must reach the merge failure: {error:?}"
    );
    let rendered = error.to_string();
    assert!(
        rendered.contains("environment key `wrap` conflicts"),
        "the diagnostic must name the overlapping key: {rendered}"
    );
    assert!(
        rendered.contains("found object and bool"),
        "the diagnostic must name both conflicting types: {rendered}"
    );
}

/// A typed option equal to the compiled default still outranks a lower layer.
///
/// The value is the parser's own default, so a layer that treated "equal to
/// the default" as "not typed" would leave the environment's list in effect.
/// The command line is judged by provenance, and this pins that reading for
/// the one setting whose default is a value rather than `false`.
#[test]
fn a_typed_default_extension_list_outranks_the_environment() {
    let fixture = Fixture::new();
    let mut environment = fixture.environment();
    environment.insert("MDTABLEFIX_MD_EXTS", "yaml");

    let settings = resolve(
        &["mdtablefix", "--md-exts", "md,mdc,markdown"],
        &environment,
    )
    .expect("the layers resolve");

    assert_eq!(
        settings.md_exts.iter().collect::<Vec<_>>().join(","),
        "md,mdc,markdown",
        "the typed default must outrank the environment"
    );
}

/// A missing selected file is fatal beside a valid discovered file.
///
/// Automatic discovery would have loaded the user file, so a resolver that
/// treated the selector as optional would succeed here. The run must instead
/// report the required file it could not read.
#[test]
fn a_missing_selector_is_fatal_beside_a_valid_discovered_file() {
    let fixture = Fixture::new();
    fixture.place(Scope::User, "ellipsis = true\n");
    let mut environment = fixture.environment();
    environment.insert("MDTABLEFIX_CONFIG_PATH", fixture.root().join("absent.toml"));

    let error = resolve(&["mdtablefix"], &environment).expect_err("the selected file is required");

    assert!(
        matches!(&error, ConfigError::Merge(_)),
        "the missing required file must reach the merge failure: {error:?}"
    );
    assert!(
        error
            .to_string()
            .contains("required configuration file not found"),
        "{error}"
    );
}

/// A malformed selected file is fatal beside a valid discovered file.
///
/// The user file is the automatic candidate the selector suppresses. Its
/// presence is what distinguishes this case from the plain malformed-file
/// test: an optional selector would fall back to it and the run would succeed
/// under settings the user did not select.
#[test]
fn a_malformed_selector_is_fatal_beside_a_valid_discovered_file() {
    let fixture = Fixture::new();
    fixture.place(Scope::User, "ellipsis = true\n");
    let environment = fixture.selecting("wrap = \n");

    let error = resolve(&["mdtablefix"], &environment).expect_err("the selected file is required");

    assert!(
        matches!(&error, ConfigError::Merge(_)),
        "the parse failure must reach the merge failure: {error:?}"
    );
    assert!(error.to_string().contains("TOML parse error"), "{error}");
}
