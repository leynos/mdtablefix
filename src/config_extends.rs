//! Refusing the inherited `extends` key before any file is loaded.
//!
//! `ortho_config` expands an `extends` chain itself: a file that names a
//! parent causes the parent to be read and parsed first. Neither the crate's
//! features nor its builder offers a way to turn that off, and the selector
//! machinery that could load files by hand is private. A configuration file in a
//! working directory could therefore name `../credentials`, and the parent would
//! be read.
//!
//! Reading is not the danger by itself; printing is. The loader validates TOML
//! with a parser whose error quotes the offending source line, and the
//! composition root prints configuration errors to standard error. A malformed
//! parent — a credentials file is malformed TOML almost by definition — would
//! therefore put one of its lines into the log of any run started in that
//! directory.
//!
//! This module closes the route before the loader runs. It reads the same files
//! the policy is about to read and refuses any that declares a top-level
//! `extends`. For a stable path, then, no parent is ever opened; a concurrent
//! replacement after the pre-scan can still redirect the loader, as
//! [`ConfigError::UnsafeSymlink`] documents. Refusing is a deliberate narrowing
//! rather than a loss: inheritance has never been documented for this tool, its
//! settings are a flat list of switches, and a file that wants to share them can
//! state them directly.
//!
//! The pre-scan has to see exactly the files the policy will load, or it either
//! misses one or rejects a file that would have been ignored. It therefore
//! applies the policy's own order: a selected path, when the selector names one,
//! suppresses automatic discovery entirely, and only otherwise are the
//! discovered candidates consulted. [`super::merged_config`] passes the same
//! discovery and the same environment source to both, so the two cannot disagree
//! about *where* to look.
//!
//! It also reads each file the way the loader does, in the loader's order:
//! canonicalize the candidate, refuse it when the resolved target leaves the
//! candidate's directory, ask the target's parent-directory capability for its
//! metadata, then open a separate capability to read a regular file. The
//! metadata check and the read are therefore separate operations; a concurrent
//! replacement between them can change the entry observed, as
//! [`ConfigError::UnsafeSymlink`] documents. The order is load-bearing. The loader follows a
//! symlink wherever it points, so a committed dotfile link could make it read, and quote a line
//! from, any file the user can read; refusing an outward target before the loader runs
//! restores the confinement the pre-v0.12 loader enforced. Opening a candidate
//! before statting it would block forever on a FIFO the loader rejects. Either
//! way the pre-scan would be looking at bytes the loader never would, so it
//! repeats the sequence rather than approximating it.

use std::{
    ffi::OsString,
    io,
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use ortho_config::{ConfigDiscovery, EnvSource, file::canonicalise, toml};

use super::{ConfigError, schema::SELECTOR_VARIABLE};

/// The key whose presence makes a file refuse to load.
const EXTENDS_KEY: &str = "extends";

/// Rejects a candidate that leaves its directory, or declares `extends`.
///
/// The check runs before resolution, so a refused file stops the run rather
/// than being loaded and reported afterwards. A candidate whose canonical
/// target lies outside the candidate's directory is refused path-only: the
/// loader would read that target, and a malformed file would put one of its
/// lines into the diagnostic the composition root prints. A file the loader
/// will not read — absent or not a regular file — and one that is not valid
/// TOML are otherwise left alone: the loader meets them next and reports them
/// with the diagnostic this tool already documents.
pub(super) fn refuse(
    discovery: &ConfigDiscovery,
    lookup: &dyn EnvSource,
) -> Result<(), ConfigError> {
    for path in inputs(discovery, lookup) {
        let Ok(resolved) = canonicalise(&path) else {
            continue;
        };
        if escapes_directory(&path, &resolved) {
            return Err(ConfigError::UnsafeSymlink { path });
        }
        if declares_extends(&resolved) {
            return Err(ConfigError::UnsupportedExtends { path });
        }
    }

    Ok(())
}

/// Whether `resolved` lies outside the directory `path` names.
///
/// `resolved` is the canonical target; the candidate's parent is canonicalized
/// too, so a symlinked parent component does not look like an escape. A target
/// beneath that directory — a same-directory relative link, or a link into a
/// subdirectory — is allowed; anything else is refused before the loader can
/// read it. A parent that does not canonicalize is left to the loader, which
/// reports the missing directory itself.
fn escapes_directory(path: &Path, resolved: &Path) -> bool {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let Ok(directory) = canonicalise(parent) else {
        return false;
    };

    !resolved.starts_with(directory)
}

/// The files the policy will attempt to load, in the order it attempts them.
///
/// A selector that names a path is exclusive: `ConfigFilePolicy` loads that file
/// and nothing else, whatever else exists. Mirroring that here is what keeps a
/// broken user file from failing a run whose selector names a good one.
fn inputs(discovery: &ConfigDiscovery, lookup: &dyn EnvSource) -> Vec<PathBuf> {
    selected_path(lookup).map_or_else(|| discovery.candidates(), |path| vec![path])
}

/// The path `MDTABLEFIX_CONFIG_PATH` names, when it names one.
///
/// This repeats `ConfigPathSelector`'s rule — set and non-empty — because the
/// selector resolves internally and reports its answer only by loading the file.
/// The two must agree exactly; a test pins the exclusive case so a future
/// divergence is caught rather than silently widening the pre-scan.
fn selected_path(lookup: &dyn EnvSource) -> Option<PathBuf> {
    lookup
        .get(SELECTOR_VARIABLE)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// Whether `resolved` is valid TOML declaring a top-level `extends` key.
///
/// `resolved` is a canonical target that stayed inside the candidate's
/// directory. It is statted through its own parent capability, and only a
/// regular file is read; a file that is not a regular file is left to the
/// loader, which reports it path-only, while one that is not valid TOML is
/// also left to the loader, whose diagnostic quotes the offending line rather
/// than reporting only the path. Statting before reading still keeps the
/// pre-scan from blocking on a FIFO the loader rejects.
///
/// A type other than string still counts: `extends = 5` is refused here rather
/// than left for the loader to reject, because the key is the thing this module
/// exists to keep out of the loader's reach.
fn declares_extends(resolved: &Path) -> bool {
    if !is_regular_file(resolved) {
        return false;
    }
    let Ok(text) = read_file(resolved) else {
        return false;
    };
    let Ok(document) = toml::from_str::<toml::Value>(&text) else {
        return false;
    };

    document.get(EXTENDS_KEY).is_some()
}

/// Whether `path` names a regular file the loader would go on to read.
///
/// `path` is a canonical target, so its final component is not a symlink. The
/// parent is still opened as a capability and the entry statted relative to it,
/// which is the check the loader applies before it reads. A directory, FIFO,
/// socket, or device is refused without being opened.
fn is_regular_file(path: &Path) -> bool {
    let Some((directory, file_name)) = parent_capability(path) else {
        return false;
    };

    matches!(directory.metadata(file_name), Ok(metadata) if metadata.is_file())
}

/// Opens `path`'s parent as a capability, with the bare name inside it.
///
/// The parent is opened as a capability rather than the file being opened by
/// absolute path, so the read is confined to the directory the path names.
/// Each caller opens its own capability: `is_regular_file` and `read_file` are
/// separate operations, so a concurrent replacement between them can change
/// which entry is observed. That race is documented on
/// `ConfigError::UnsafeSymlink`.
fn parent_capability(path: &Path) -> Option<(Dir, OsString)> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path.file_name()?.to_owned();
    let directory = Dir::open_ambient_dir(parent, ambient_authority()).ok()?;

    Some((directory, file_name))
}

/// Reads `path` through its parent directory's capability.
fn read_file(path: &Path) -> io::Result<String> {
    let (directory, file_name) = parent_capability(path)
        .ok_or_else(|| io::Error::other("configuration path has no file name"))?;

    directory.read_to_string(file_name)
}
