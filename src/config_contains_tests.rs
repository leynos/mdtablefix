//! Generated symlink layouts for the containment boundary.
//!
//! Each case builds a real filesystem fixture and classifies it as inside or
//! outside while constructing it. That classification is the oracle; the test
//! never recomputes the expectation with the production `starts_with`
//! predicate.
//!
//! Declared only under `cfg(all(test, unix))`, so the module exists only for
//! the binary's Unix test build.

use std::path::PathBuf;

use anyhow::Context;
use proptest::prelude::*;

use super::{
    ConfigError,
    test_support::{Fixture, resolve, write},
};

/// A generated symlink layout.
#[derive(Debug, Clone)]
enum LinkLayout {
    /// A relative target at the given depth inside the candidate directory.
    Inside(Vec<&'static str>),
    /// A sibling directory whose name shares the candidate's prefix.
    Sibling(String),
    /// A two-link chain ending inside the candidate directory.
    ChainInside,
    /// A two-link chain ending in a sibling directory.
    ChainOutside(String),
    /// The configuration root is itself a symlink to the real directory.
    SymlinkedRoot,
}

/// Generates one layout across the shapes the boundary must classify.
fn layout_strategy() -> impl Strategy<Value = LinkLayout> {
    let inside = prop::collection::vec(prop::sample::select(vec!["sub", "nested", "deep"]), 1..3)
        .prop_map(LinkLayout::Inside);
    let sibling = prop::sample::select(vec!["mdtablefix2", "mdtablefix-backup"])
        .prop_map(|name| LinkLayout::Sibling(name.to_owned()));
    let chain_outside = prop::sample::select(vec!["mdtablefix2", "mdtablefix-backup"])
        .prop_map(|name| LinkLayout::ChainOutside(name.to_owned()));

    prop_oneof![
        inside,
        sibling,
        Just(LinkLayout::ChainInside),
        chain_outside,
        Just(LinkLayout::SymlinkedRoot),
    ]
}

/// Builds `layout`, returning the fixture, its classification and an
/// optional `XDG_CONFIG_HOME` override for the symlinked-root shape.
fn build_layout(layout: &LinkLayout) -> anyhow::Result<(Fixture, bool, Option<PathBuf>)> {
    let fixture = Fixture::new();
    let xdg = fixture.base("xdg");
    let candidate_dir = xdg.join("mdtablefix");
    std::fs::create_dir_all(&candidate_dir).context("create the candidate directory")?;
    let candidate = candidate_dir.join("config.toml");
    Ok(match layout {
        LinkLayout::Inside(segments) => {
            let mut relative = PathBuf::new();
            for segment in segments {
                relative.push(segment);
            }
            relative.push("target.toml");
            write(&candidate_dir.join(&relative), "wrap = true\n");
            std::os::unix::fs::symlink(&relative, &candidate).context("create the symlink")?;
            (fixture, true, None)
        }
        LinkLayout::Sibling(name) => {
            write(&xdg.join(name).join("target.toml"), "wrap = true\n");
            let relative = PathBuf::from("..").join(name).join("target.toml");
            std::os::unix::fs::symlink(&relative, &candidate).context("create the symlink")?;
            (fixture, false, None)
        }
        LinkLayout::ChainInside => {
            write(&candidate_dir.join("target.toml"), "wrap = true\n");
            std::os::unix::fs::symlink("target.toml", candidate_dir.join("hop.toml"))
                .context("create the first link")?;
            std::os::unix::fs::symlink("hop.toml", &candidate)
                .context("create the candidate link")?;
            (fixture, true, None)
        }
        LinkLayout::ChainOutside(name) => {
            write(&xdg.join(name).join("target.toml"), "wrap = true\n");
            let outside = PathBuf::from("..").join(name).join("target.toml");
            std::os::unix::fs::symlink(&outside, candidate_dir.join("hop.toml"))
                .context("create the first link")?;
            std::os::unix::fs::symlink("hop.toml", &candidate)
                .context("create the candidate link")?;
            (fixture, false, None)
        }
        LinkLayout::SymlinkedRoot => {
            write(&candidate_dir.join("target.toml"), "wrap = true\n");
            std::os::unix::fs::symlink("target.toml", &candidate)
                .context("create the candidate link")?;
            let linked = fixture.root().join("linked-xdg");
            std::os::unix::fs::symlink(&xdg, &linked).context("create the directory symlink")?;
            (fixture, true, Some(linked))
        }
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// A candidate symlink is classified by where its target lands.
    ///
    /// Inside layouts load valid configuration and apply the target's
    /// `wrap = true`; outside layouts are refused as `UnsafeSymlink`
    /// before the loader reads them. The layout's construction-time
    /// classification is the independent oracle.
    #[test]
    fn candidate_symlinks_are_classified_by_their_target(layout in layout_strategy()) {
        let (fixture, is_inside, xdg_override) = build_layout(&layout)
            .map_err(|error| TestCaseError::fail(format!("{error:#}")))?;
        let mut environment = fixture.environment();
        if let Some(path) = xdg_override {
            environment.insert("XDG_CONFIG_HOME", path);
        }

        let result = resolve(&["mdtablefix"], &environment);

        if is_inside {
            let settings = result.expect("an inside target loads");
            prop_assert!(
                settings.opts.wrap,
                "the target's setting must apply for {:?}",
                layout
            );
        } else {
            let error = result.expect_err("an outside target is refused");
            prop_assert!(
                matches!(&error, ConfigError::UnsafeSymlink { .. }),
                "layout {:?} produced {error:?}",
                layout
            );
        }
    }
}
