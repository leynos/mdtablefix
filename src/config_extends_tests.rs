//! Tests for the `extends` refusal and its agreement with the file loader.
//!
//! The pre-scan in [`super::extends`] reads the files the policy is about to
//! load, so these cases are about the two walks seeing the same bytes rather
//! than about the general failure vocabulary. A file is refused because its
//! parsed table declares `extends`; a candidate the loader will not read is
//! left to the loader's own diagnostic.
//!
//! Every case drives the shared in-process fixture, so nothing here reads or
//! mutates the process environment.

#[cfg(unix)]
use std::path::Path;

use proptest::prelude::*;

use super::{
    ConfigError,
    test_support::{Fixture, Scope, resolve, write},
};

/// An `extends` key is refused before the parent is opened.
///
/// The parent is written beside the declaring file and is valid TOML, so the
/// refusal cannot be explained by a path that resolves to nothing or by a
/// parent the loader could not parse: the only reason this run fails is that
/// the key itself is refused. The diagnostic names the declaring file and
/// never the parent, so nothing derived from the parent's bytes can reach it.
///
/// The `..` form of the disclosure is covered at the process level, where the
/// parent really does live outside the working directory.
#[test]
fn an_extends_key_is_refused_before_the_parent_is_read() {
    let fixture = Fixture::new();
    let parent = fixture.root().join("parent-that-must-not-be-read.toml");
    write(&parent, "wrap = true\n");
    let environment = fixture.selecting("extends = \"parent-that-must-not-be-read.toml\"\n");

    let error = resolve(&["mdtablefix"], &environment).expect_err("inheritances are refused");

    let rendered = error.to_string();
    assert!(
        matches!(&error, ConfigError::UnsupportedExtends { .. }),
        "{error:?}"
    );
    assert!(rendered.contains("does not support"), "{rendered}");
    assert!(
        !rendered.contains("parent-that-must-not-be-read"),
        "the diagnostic must not name the parent: {rendered}"
    );
}

/// The refusal applies to a discovered file, not only a selected one.
#[test]
fn an_extends_key_in_a_discovered_file_is_refused() {
    let fixture = Fixture::new();
    fixture.place(Scope::User, "extends = \"base.toml\"\n");

    let error = resolve(&["mdtablefix"], &fixture.environment())
        .expect_err("a discovered inheritance is refused");

    assert!(
        matches!(&error, ConfigError::UnsupportedExtends { .. }),
        "{error:?}"
    );
}

/// A candidate reached through a symlink is judged by its target's contents.
///
/// The pre-scan and the loader must agree about which file a path names. A
/// relative symlink inside the candidate's directory stays inside the
/// capability both open, so both follow it; a read that stopped at the link
/// itself would see no `extends` and let the loader expand the chain.
///
/// The target is deliberately valid TOML that declares `extends`, so the file
/// is loadable by the loader and refused only by this module. A malformed file
/// would prove nothing, because the loader would reject it too.
#[cfg(unix)]
#[test]
fn a_candidate_reached_through_a_symlink_is_judged_by_its_target() {
    let fixture = Fixture::new();
    let link = fixture.base("xdg").join("mdtablefix").join("config.toml");
    let directory = link.parent().expect("the link has a parent").to_path_buf();
    std::fs::create_dir_all(&directory).expect("create the configuration directory");
    write(
        &directory.join("dotfiles.toml"),
        "extends = \"somewhere.toml\"\n",
    );
    // A relative target, because the capability both sides open follows one
    // inside its own directory and refuses an absolute path even when that
    // path names the same directory.
    std::os::unix::fs::symlink("dotfiles.toml", &link).expect("create the symlink");
    let environment = fixture.environment();

    let error = resolve(&["mdtablefix"], &environment)
        .expect_err("a symlinked declaration is refused like any other");

    assert!(
        matches!(&error, ConfigError::UnsupportedExtends { .. }),
        "the pre-scan must judge the target, not the link: {error:?}"
    );
}

/// An outward symlink is refused before its target is read.
///
/// The loader follows a link wherever it points, and a malformed target would
/// put one of its lines into the diagnostic the composition root prints. A
/// committed dotfile link could therefore disclose any readable file, so the
/// pre-scan refuses the link itself, path-only, and never reads the target.
///
/// The target is deliberately malformed and holds a marker: without the
/// refusal the loader would read it and quote that line, so the marker's
/// absence is the contract rather than an incidental detail.
#[cfg(unix)]
#[test]
fn an_outward_symlink_is_refused_before_its_target_is_read() {
    let fixture = Fixture::new();
    let outside = fixture.base("outside");
    let target = outside.join("credentials");
    write(&target, "api_key = hunter2\n");
    let candidate = fixture.base("xdg").join("mdtablefix").join("config.toml");
    std::fs::create_dir_all(candidate.parent().expect("the candidate has a parent"))
        .expect("create the configuration directory");
    escaping_symlink(&candidate, &target);
    let environment = fixture.environment();

    let error = resolve(&["mdtablefix"], &environment)
        .expect_err("the link is refused before its target is read");

    assert!(
        matches!(&error, ConfigError::UnsafeSymlink { .. }),
        "the pre-scan must refuse the link itself: {error:?}"
    );
    let rendered = error.to_string();
    assert!(
        rendered.contains("symbolic link"),
        "the diagnostic names the link: {rendered}"
    );
    assert!(
        !rendered.contains("hunter2"),
        "the target's content must never reach the diagnostic: {rendered}"
    );
}

/// A candidate that is not a regular file is left to the loader.
///
/// The loader stats a candidate before it opens it, so a FIFO is refused
/// without its bytes being read. The pre-scan repeats that sequence and skips
/// the entry, so the diagnostic is the loader's own file error and not this
/// module's refusal. A pre-scan that opened the candidate rather than statting
/// it would block forever, which is why this is worth pinning rather than
/// leaving to inspection.
#[cfg(unix)]
#[test]
fn a_candidate_that_is_not_a_regular_file_is_left_to_the_loader() {
    let fixture = Fixture::new();
    let candidate = fixture.base("xdg").join("mdtablefix").join("config.toml");
    std::fs::create_dir_all(candidate.parent().expect("the candidate has a parent"))
        .expect("create the configuration directory");
    fifo(&candidate);
    let environment = fixture.environment();

    let error = resolve(&["mdtablefix"], &environment)
        .expect_err("the loader refuses a candidate it will not read");

    let rendered = error.to_string();
    assert!(
        !matches!(&error, ConfigError::UnsupportedExtends { .. }),
        "the pre-scan must not read this candidate: {error:?}"
    );
    assert!(
        rendered.contains("not a regular file"),
        "the loader names the reason: {rendered}"
    );
}

/// A link into a subdirectory of the candidate's directory is still read.
///
/// The refusal is about leaving the candidate's directory, not about changing
/// directories within it. A dotfile link into a checked-in subdirectory is
/// therefore followed like a same-directory link, and a declaration there is
/// refused as `UnsupportedExtends`.
#[cfg(unix)]
#[test]
fn a_link_into_a_subdirectory_is_judged_by_its_target() {
    let fixture = Fixture::new();
    let directory = fixture.base("xdg").join("mdtablefix");
    let shared = directory.join("shared");
    std::fs::create_dir_all(&shared).expect("create the shared directory");
    write(&shared.join("base.toml"), "extends = \"parent.toml\"\n");
    let link = directory.join("config.toml");
    std::os::unix::fs::symlink("shared/base.toml", &link).expect("create the symlink");
    let environment = fixture.environment();

    let error =
        resolve(&["mdtablefix"], &environment).expect_err("a declaration in the target is refused");

    assert!(
        matches!(&error, ConfigError::UnsupportedExtends { .. }),
        "the target inside the directory must be judged by its contents: {error:?}"
    );
}

/// A symlinked configuration root is not mistaken for an escaping target.
///
/// The candidate's directory is canonicalized before containment is judged, so
/// a configuration root that is itself a link to another directory is allowed;
/// only the target's relationship to that directory matters.
#[cfg(unix)]
#[test]
fn a_symlinked_configuration_root_is_not_an_escape() {
    let fixture = Fixture::new();
    let real = fixture.base("xdg");
    write(
        &real.join("mdtablefix").join("config.toml"),
        "wrap = true\n",
    );
    let linked = fixture.root().join("linked-xdg");
    std::os::unix::fs::symlink(&real, &linked).expect("create the directory symlink");
    let mut environment = fixture.environment();
    environment.insert("XDG_CONFIG_HOME", linked.clone());

    let settings = resolve(&["mdtablefix"], &environment).expect("the directory link is allowed");

    assert!(settings.opts.wrap, "the discovered file must load");
}

/// A same-directory candidate symlink loads valid configuration.
///
/// The refusal is about leaving the directory, not about links in general. A
/// dotfile link to a checked-in file in the same directory is followed, and
/// the target's settings apply.
#[cfg(unix)]
#[test]
fn a_same_directory_symlink_loads_valid_configuration() {
    let fixture = Fixture::new();
    let directory = fixture.base("xdg").join("mdtablefix");
    std::fs::create_dir_all(&directory).expect("create the configuration directory");
    write(&directory.join("dotfiles.toml"), "wrap = true\n");
    std::os::unix::fs::symlink("dotfiles.toml", directory.join("config.toml"))
        .expect("create the symlink");
    let environment = fixture.environment();

    let settings = resolve(&["mdtablefix"], &environment).expect("the linked file loads");

    assert!(settings.opts.wrap, "the target's setting must apply");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// The containment decision matches canonical component paths.
    ///
    /// A target with one or more parent hops leaves the candidate directory
    /// even when its first name shares a prefix with that directory; a string
    /// prefix check would wrongly admit `mdtablefix2`. Zero hops stays inside
    /// at any depth. The oracle is the generated hop count, not the function
    /// under test.
    #[test]
    fn containment_matches_canonical_component_paths(
        inner in prop::collection::vec(
            prop::sample::select(vec![
                "sub", "nested", "conf", "config", "configx", "mdtablefix2",
            ]),
            1..4,
        ),
        parent_hops in 0usize..3,
    ) {
        let fixture = Fixture::new();
        let candidate_dir = fixture.base("xdg").join("mdtablefix");
        std::fs::create_dir_all(&candidate_dir).expect("create the candidate directory");
        let mut target = candidate_dir.clone();
        for _ in 0..parent_hops {
            target.push("..");
        }
        for segment in &inner {
            target.push(segment);
        }
        write(&target, "wrap = true\n");
        let candidate = candidate_dir.join("candidate.toml");
        let resolved = std::fs::canonicalize(&target).expect("canonicalize the target");

        let escapes = super::extends::escapes_directory(&candidate, &resolved);

        prop_assert_eq!(
            escapes,
            parent_hops > 0,
            "target {:?} under {:?} with {} parent hops",
            target,
            candidate_dir,
            parent_hops
        );
    }
}

/// Installs a link that climbs out of the candidate's directory.
#[cfg(unix)]
fn escaping_symlink(candidate: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, candidate).expect("create the symlink");
}

/// Installs a FIFO, which is not a regular file.
#[cfg(unix)]
fn fifo(candidate: &Path) {
    let status = std::process::Command::new("mkfifo")
        .arg(candidate)
        .status()
        .expect("run mkfifo");

    assert!(status.success(), "mkfifo failed: {status}");
}
