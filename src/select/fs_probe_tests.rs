//! Tests for the working-tree probe, against a real temporary tree.
//!
//! The cases that state how a *failure* to read is classified are beside these,
//! in `fs_probe_failure_tests.rs`: they call the predicates directly rather than
//! through the probe, and each file keeps the fixture it needs so that neither
//! has to reach into the other.

use anyhow::{Context, Result};
use camino::{Utf8Path, Utf8PathBuf};
use rstest::{fixture, rstest};
use tempfile::TempDir;

use super::AmbientPathProbe;
// `ProbeFailureKind` is named only by the symbolic-link-loop test, which is
// Unix-only because the kernel's mapping of a loop to an `io::ErrorKind` is not
// stable enough to pin — so the import has to be Unix-only as well, or it is an
// unused import on Windows and this crate's test targets deny warnings.
#[cfg(unix)]
use crate::select::policy::ProbeFailureKind;
use crate::select::{
    extensions::ExtensionFilter,
    policy::{CandidatePath, PathKind, PathProbe, select_files},
};

fn at(path: &str) -> CandidatePath { CandidatePath::new(path.to_owned()) }

/// `directory` as the UTF-8 path a test works in.
fn as_path(directory: &TempDir) -> Result<Utf8PathBuf> {
    Utf8PathBuf::from_path_buf(directory.path().to_path_buf())
        .map_err(|path| anyhow::anyhow!("non-UTF-8 temporary path: {}", path.display()))
}

/// A temporary tree, handed over as the guard that removes it.
///
/// The guard is the fixture's value and a test takes it as an argument, so the
/// binding the fixture machinery generates in the test body owns it for as long
/// as the test runs; the path is derived from it there. Nothing destructures a
/// tuple and nothing can drop the tree early — and a *derived* fixture would:
/// a fixture's dependencies are injected by value, so one taking this guard
/// would delete the tree as it returned.
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn temp_root() -> Result<TempDir> { tempfile::tempdir().context("create a temporary directory") }

/// A second temporary tree, for the case that needs somewhere outside the first.
///
/// Confinement is a relation between two trees, so the case that asserts a
/// candidate escapes needs both: the tree the probe is confined to, and the one
/// the link points at.
#[cfg(unix)]
#[test_macros::allow_fixture_expansion_lints]
#[fixture]
fn elsewhere_root() -> Result<TempDir> {
    tempfile::tempdir().context("create a second temporary directory")
}

fn write(root: &Utf8Path, name: &str, content: &str) -> Result<()> {
    let path = root.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).context("create the fixture directory")?;
    }
    std::fs::write(&path, content).with_context(|| format!("write fixture {path}"))?;
    Ok(())
}

/// The probe's verdict for the fixtures that have one.
///
/// The cases that exercise a *failure* call [`AmbientPathProbe::probe`]
/// directly, so the test can assert on the returned failure.
fn probe(root: &Utf8Path, path: &str) -> Result<PathKind> {
    AmbientPathProbe::new(root)
        .probe(&at(path))
        .with_context(|| format!("probe fixture candidate {path}"))
}

/// The selection over `candidates` in `root`, with the ambient probe.
fn selected_in(root: &Utf8Path, candidates: &[CandidatePath]) -> Result<Vec<CandidatePath>> {
    select_files(
        candidates,
        &ExtensionFilter::default(),
        &AmbientPathProbe::new(root),
    )
    .context("select fixture candidates")
}

#[rstest]
fn a_regular_file_is_identified_by_an_absolute_canonical_path(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    write(&root, "docs/guide.md", "|A|B|\n")?;

    let PathKind::RegularFile(identity) = probe(&root, "docs/guide.md")? else {
        anyhow::bail!("docs/guide.md is a regular file");
    };
    anyhow::ensure!(
        Utf8Path::new(identity.as_str()).is_absolute(),
        "{identity:?}"
    );
    // Compared by path components rather than as text, so the assertion holds
    // where the platform spells the separator the other way round. A canonical
    // path is also the platform's own spelling of the absolute path, which on
    // Windows prefixes it with the verbatim marker.
    anyhow::ensure!(
        Utf8Path::new(identity.as_str()).ends_with(Utf8Path::new("docs").join("guide.md")),
        "{identity:?}"
    );
    anyhow::ensure!(Utf8Path::new(identity.as_str()).file_name() == Some("guide.md"));
    Ok(())
}

#[cfg(unix)]
#[rstest]
fn a_symlink_is_a_link_even_when_its_target_is_a_regular_file(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    write(&root, "src/lib.rs", "fn main() {}\n")?;
    std::os::unix::fs::symlink("src/lib.rs", root.join("alias.md"))
        .expect("create the fixture symlink");

    // The premise: following the link would report a regular file, so this case
    // fails for an implementation that reads `metadata` rather than
    // `symlink_metadata`.
    anyhow::ensure!(
        std::fs::metadata(root.join("alias.md"))
            .expect("follow the fixture symlink")
            .is_file(),
        "the link must point at a regular file, or the case proves nothing"
    );
    anyhow::ensure!(probe(&root, "alias.md")? == PathKind::Symlink);
    Ok(())
}

/// The escape a symlinked directory makes possible, and the reason the probe
/// compares canonical paths.
///
/// `symlink_metadata` does not follow the final component, but it does follow
/// an ancestor, so a tracked `docs/guide.md` whose `docs` is now a link out of
/// the tree is reported as a regular file. Selecting it would write through the
/// link, to a file the selection never named.
#[cfg(unix)]
#[rstest]
fn a_candidate_behind_a_symlinked_directory_is_outside_the_root(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
    #[from(elsewhere_root)] elsewhere_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    let elsewhere_root = elsewhere_root_result?;
    let elsewhere = as_path(&elsewhere_root)?;
    write(&elsewhere, "guide.md", "|A|B|\n")?;
    std::os::unix::fs::symlink(&elsewhere, root.join("docs")).expect("link the fixture directory");

    // The premise: the candidate is a regular file where the link points, so
    // this case fails for an implementation that never leaves `root`.
    anyhow::ensure!(
        elsewhere.join("guide.md").is_file(),
        "the link must point at a regular file, or the case proves nothing"
    );
    anyhow::ensure!(probe(&root, "docs/guide.md")? == PathKind::OutsideRoot);

    let selected = selected_in(&root, &[at("docs/guide.md")])?;
    anyhow::ensure!(
        selected.is_empty(),
        "a candidate that leaves the tree is not selected, got {selected:?}"
    );
    Ok(())
}

/// Confinement permits an in-tree link among a candidate's ancestors or at the
/// root itself. Both sides must be canonicalized, rather than rejecting links
/// or canonicalizing only the candidate.
#[cfg(unix)]
#[rstest]
#[case::a_candidate_behind_an_in_tree_link_is_confined(None)]
#[case::a_root_reached_through_a_link_still_confines_its_candidates(Some("link"))]
fn in_tree_links_preserve_candidate_confinement(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
    #[case] root_alias: Option<&str>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    let (fixture_name, link_name, link_message, invariant_message) = root_alias.map_or(
        (
            "real/guide.md",
            "docs",
            "link the fixture directory",
            "a link to a directory inside the tree is still inside the tree",
        ),
        |alias| {
            (
                "real/docs/guide.md",
                alias,
                "link the fixture root",
                "a root named through a link is the same tree as the one it names",
            )
        },
    );
    write(&root, fixture_name, "|A|B|\n")?;
    let link_path = root.join(link_name);
    std::os::unix::fs::symlink("real", &link_path)
        .with_context(|| format!("{link_message}: {link_path}"))?;
    let aliased_root = root_alias.map(|alias| root.join(alias));
    let probe_root = aliased_root.as_deref().unwrap_or(root.as_path());

    anyhow::ensure!(
        matches!(
            probe(probe_root, "docs/guide.md")?,
            PathKind::RegularFile(_)
        ),
        "{invariant_message}"
    );
    Ok(())
}

#[rstest]
fn an_absent_path_is_missing(#[from(temp_root)] temp_root_result: Result<TempDir>) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    anyhow::ensure!(probe(&root, "docs/gone.md")? == PathKind::Missing);
    anyhow::ensure!(
        probe(&root, "docs/gone.md/deeper.md")? == PathKind::Missing,
        "a path whose parent is absent is not a regular file"
    );
    Ok(())
}

#[rstest]
fn a_directory_is_neither_a_regular_file_nor_a_symlink(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    std::fs::create_dir_all(root.join("docs")).expect("create the fixture directory");
    anyhow::ensure!(probe(&root, "docs")? == PathKind::Other);
    Ok(())
}

/// A loop among a candidate's ancestors is a question the probe could not ask,
/// not an absence.
///
/// Stated as "not `NotFound`" rather than as a specific kind: the kernel reports
/// the loop, and which [`std::io::ErrorKind`] the platform maps it to is not
/// this tool's to pin — on this project's pinned toolchain the loop kind is
/// still unstable.
#[cfg(unix)]
#[rstest]
fn a_symbolic_link_loop_is_an_error_rather_than_a_missing_file(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    // A loop between ancestors, not in the final component: the probe reads
    // `symlink_metadata`, so a candidate that *is* a link is classified as one
    // without the kernel ever resolving it.
    std::os::unix::fs::symlink("b", root.join("a")).expect("create the fixture symlink");
    std::os::unix::fs::symlink("a", root.join("b")).expect("create the fixture symlink");

    let error = AmbientPathProbe::new(&root)
        .probe(&at("a/guide.md"))
        .expect_err("a link loop is not an absence, and not an answer");
    anyhow::ensure!(error.path == at("a/guide.md"));
    anyhow::ensure!(error.kind == ProbeFailureKind::Unreadable);
    Ok(())
}

#[rstest]
fn an_absolute_candidate_is_probed_where_it_points(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    write(&root, "docs/guide.md", "|A|B|\n")?;
    let absolute = root.join("docs/guide.md");
    anyhow::ensure!(
        probe(&root, absolute.as_str())? == probe(&root, "docs/guide.md")?,
        "a candidate is not re-rooted when it is already absolute"
    );
    Ok(())
}

#[rstest]
fn selection_over_a_real_tree_takes_regular_files_alone(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    write(&root, "docs/guide.md", "|A|B|\n")?;
    std::fs::create_dir_all(root.join("docs/subdir.md"))
        .expect("create a directory named like a document");

    let selected = selected_in(
        &root,
        &[
            at("docs/guide.md"),
            at("docs/subdir.md"),
            at("docs/gone.md"),
            at("draft.markdown"),
        ],
    )?;
    anyhow::ensure!(
        selected == [at("docs/guide.md")],
        "a directory named like a document, an absent file, and a name with a configured \
         extension that does not exist are all excluded"
    );
    Ok(())
}

/// INV-DEDUP's negative control, and the reason the identity is the canonical
/// path rather than `(st_dev, st_ino)`.
///
/// Replacement writes a temporary file and renames it over the target, so after
/// one link of a hard-link pair is formatted the other still refers to the
/// original inode: keys on the inode would collapse the pair, format one, and
/// leave the other silently stale. Two names for one inode are two directory
/// entries, and canonicalization draws exactly that line.
#[cfg(unix)]
#[rstest]
fn two_hard_links_are_two_identities_and_neither_is_dropped(
    #[from(temp_root)] temp_root_result: Result<TempDir>,
) -> Result<()> {
    use std::os::unix::fs::MetadataExt;

    let temp_root = temp_root_result?;
    let root = as_path(&temp_root)?;
    write(&root, "a.md", "|A|B|\n")?;
    std::fs::hard_link(root.join("a.md"), root.join("b.md")).expect("create the hard link");

    let first = std::fs::metadata(root.join("a.md")).expect("read the fixture");
    let second = std::fs::metadata(root.join("b.md")).expect("read the fixture");
    anyhow::ensure!(
        first.ino() == second.ino(),
        "the fixture must present one inode under two names"
    );
    anyhow::ensure!(first.nlink() == 2, "the fixture must be a hard-link pair");

    anyhow::ensure!(
        probe(&root, "a.md")? != probe(&root, "b.md")?,
        "two directory entries must keep two identities"
    );

    let selected = selected_in(&root, &[at("a.md"), at("b.md")])?;
    anyhow::ensure!(
        selected == [at("a.md"), at("b.md")],
        "neither link may be dropped, or formatting it would leave the other stale"
    );
    Ok(())
}
