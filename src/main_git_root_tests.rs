//! Exercise the real Git selection and driver with a controlled temporary tree.

use anyhow::{Context, Result};
use rstest::rstest;

use super::{FormatOpts, as_utf8, no_opts, open_dir};
use crate::{
    config::Settings,
    driver::{ExitStatus, Mode, execute},
    git_inputs,
    select::extensions::ExtensionFilter,
};

/// A document whose rewrite would add a final newline.
const SIBLING: &str = "outside document without a final newline";

/// Construct an isolated repository and sibling with distinct document contents.
fn git_fixture() -> Result<(tempfile::TempDir, cap_std::fs_utf8::Dir)> {
    let temp = tempfile::tempdir()?;
    let fixture = open_dir(temp.path())?;
    fixture.create_dir_all("repo/docs")?;
    fixture.create_dir("sibling")?;
    fixture.write("repo/docs/guide.md", "plain prose\n")?;
    fixture.write("sibling/guide.md", SIBLING)?;
    let root = as_utf8(temp.path())?.join("repo");
    let init = std::process::Command::new("git")
        .current_dir(&root)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["init", "--quiet", "--initial-branch=main"])
        .output()
        .context("initialise the isolated Git fixture")?;
    assert!(init.status.success(), "Git fixture setup failed: {init:?}");

    Ok((temp, fixture))
}

/// Between selection and dispatch the original directory either remains
/// available or is replaced by a link to a sibling temporary directory.
#[rstest]
#[case::check(Mode::Check)]
#[case::write(Mode::InPlace)]
fn git_inputs_keep_their_root(no_opts: FormatOpts, #[case] mode: Mode) -> Result<()> {
    let (temp, fixture) = git_fixture()?;
    let root = as_utf8(temp.path())?.join("repo");
    let settings = Settings {
        opts: no_opts,
        md_exts: ExtensionFilter::default(),
        git: true,
        include_untracked: true,
        allow_conflicted: true,
        mode,
        files: Vec::new(),
    };
    let before = git_inputs::resolve(&settings, mode, &root)?;
    assert_eq!(
        before.selection.selected, 1,
        "the nested file must be selected"
    );
    assert_eq!(
        execute(mode, &before.guard, before.inputs, no_opts)?,
        ExitStatus::Success,
        "an ordinary nested document must be accessible"
    );

    let selected = git_inputs::resolve(&settings, mode, &root)?;
    assert_eq!(
        selected.selection.selected, 1,
        "the same file must still be selected"
    );
    fixture.rename("repo/docs", &fixture, "repo/original")?;
    fixture.symlink("../sibling", "repo/docs")?;
    assert_eq!(
        fixture.read_to_string("repo/docs/guide.md")?,
        SIBLING,
        "the substituted name must reach the sibling from the enclosing fixture"
    );
    assert_eq!(
        execute(mode, &selected.guard, selected.inputs, no_opts)?,
        ExitStatus::Error,
        "processing must reject the changed ancestor before assessment"
    );
    assert_eq!(
        fixture.read_to_string("sibling/guide.md")?,
        SIBLING,
        "no mode may replace a document outside the selected root"
    );
    Ok(())
}
