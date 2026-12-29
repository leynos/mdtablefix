//! Identity checks at the Git selection and document I/O boundaries.

use std::{io, sync::Arc};

use camino::{Utf8Path, Utf8PathBuf};
use cap_fs_ext::MetadataExt;
use cap_std::{
    ambient_authority,
    fs_utf8::{Dir, Metadata},
};

/// Device and file number, independent of a path's spelling.
#[derive(Debug, PartialEq, Eq)]
struct Identity(u64, u64);

impl Identity {
    /// Windows requires handle-derived metadata for both identifiers.
    fn from_metadata(metadata: &Metadata) -> Self { Self(metadata.dev(), metadata.ino()) }

    /// Reject a changed object, including a replacement with identical bytes.
    fn require(&self, current: &Self) -> io::Result<()> {
        if self == current {
            Ok(())
        } else {
            Err(io::Error::other("Git selection identity changed"))
        }
    }
}

/// One directory handle shared across the entire selection.
#[derive(Debug)]
pub(crate) struct GitRoot {
    /// Retained authority for every selected path.
    directory: Dir,
    /// Ambient Git directory name checked against the handle.
    path: Utf8PathBuf,
}

impl GitRoot {
    /// Bind the ambient name used by Git to the directory used for document I/O.
    pub(crate) fn open(path: &Utf8Path) -> io::Result<Self> {
        let directory = Dir::open_ambient_dir(path, ambient_authority())?;
        let root = Self {
            directory,
            path: path.to_owned(),
        };
        root.verify()?;
        Ok(root)
    }

    /// Check that the ambient name still designates the retained root.
    pub(crate) fn verify(&self) -> io::Result<()> {
        let current = Dir::open_ambient_dir(&self.path, ambient_authority())?;
        Identity::from_metadata(&self.directory.dir_metadata()?)
            .require(&Identity::from_metadata(&current.dir_metadata()?))
    }

    /// Resolve a canonical key, rejecting even an in-tree redirection.
    fn parent(&self, relative: &Utf8Path) -> io::Result<Dir> {
        if self.directory.canonicalize(relative)? != relative {
            return Err(io::Error::other("Git selection was redirected"));
        }
        match relative.parent().filter(|path| !path.as_str().is_empty()) {
            Some(parent) => self.directory.open_dir(parent),
            None => self.directory.try_clone(),
        }
    }
}

/// Selected identities without one permanently open descriptor per file.
#[derive(Debug)]
pub(crate) struct GitBinding {
    /// Root shared with the Git selection phase.
    root: Arc<GitRoot>,
    /// Canonical key beneath the selected root.
    relative: Utf8PathBuf,
    /// Selected parent directory identity.
    parent: Identity,
    /// Selected regular file identity.
    leaf: Identity,
}

impl GitBinding {
    /// Record the parent and regular file at the selected canonical key.
    pub(crate) fn select(root: Arc<GitRoot>, relative: &Utf8Path) -> io::Result<Self> {
        let directory = root.parent(relative)?;
        let name = relative
            .file_name()
            .ok_or_else(|| io::Error::other("missing Git file name"))?;
        Ok(Self {
            root,
            relative: relative.to_owned(),
            parent: Identity::from_metadata(&directory.dir_metadata()?),
            leaf: leaf_identity(&directory, Utf8Path::new(name))?,
        })
    }

    /// Reopen beneath the root and compare both objects before dispatch.
    pub(super) fn open(&self) -> io::Result<(Dir, Utf8PathBuf)> {
        let directory = self.root.parent(&self.relative)?;
        let name = self
            .relative
            .file_name()
            .ok_or_else(|| io::Error::other("missing Git file name"))?;
        let key = Utf8PathBuf::from(name);
        self.verify(&directory, &key)?;
        Ok((directory, key))
    }

    /// Recheck both the held parent and the current route from the root.
    pub(super) fn verify(&self, directory: &Dir, name: &Utf8Path) -> io::Result<()> {
        self.root.verify()?;
        let current = self.root.parent(&self.relative)?;
        self.parent
            .require(&Identity::from_metadata(&current.dir_metadata()?))?;
        self.parent
            .require(&Identity::from_metadata(&directory.dir_metadata()?))?;
        self.leaf.require(&leaf_identity(directory, name)?)
    }

    /// Compare the actual open reader before consuming any bytes.
    pub(super) fn verify_reader(&self, metadata: &Metadata) -> io::Result<()> {
        self.leaf.require(&Identity::from_metadata(metadata))
    }
}

/// Listing may inspect metadata even when the document is unreadable.
fn leaf_identity(directory: &Dir, name: &Utf8Path) -> io::Result<Identity> {
    let metadata = directory.symlink_metadata(name)?;
    if !metadata.is_file() {
        return Err(io::Error::other(
            "selected path is no longer a regular file",
        ));
    }
    #[cfg(windows)]
    let metadata = {
        use cap_std::fs_utf8::{OpenOptions, OpenOptionsExt};
        // A zero-access handle queries attributes without requesting file data.
        directory
            .open_with(name, OpenOptions::new().access_mode(0))?
            .metadata()?
    };
    Ok(Identity::from_metadata(&metadata))
}

#[cfg(all(test, unix))]
mod tests {
    //! Exercise directory identity after a parent handle has been acquired.

    use std::sync::Arc;

    use camino::Utf8Path;
    use rstest::rstest;

    use super::{GitBinding, GitRoot};

    /// A held handle still works after a move, but its route no longer agrees.
    #[rstest]
    fn moved_parent_is_refused_before_io() -> anyhow::Result<()> {
        let temp = tempfile::tempdir()?;
        let path =
            Utf8Path::from_path(temp.path()).ok_or_else(|| anyhow::anyhow!("non-UTF-8 fixture"))?;
        let fixture = GitRoot::open(path)?;
        fixture.directory.create_dir_all("repo/docs")?;
        fixture.directory.write("repo/docs/a.md", "original")?;
        let root = Arc::new(GitRoot::open(&path.join("repo"))?);
        let selected = GitBinding::select(root, Utf8Path::new("docs/a.md"))?;
        let (held, key) = selected.open()?;
        fixture
            .directory
            .rename("repo/docs", &fixture.directory, "moved")?;
        fixture.directory.create_dir("repo/docs")?;
        fixture
            .directory
            .hard_link("moved/a.md", &fixture.directory, "repo/docs/a.md")?;
        assert_eq!(
            held.read_to_string(&key)?,
            "original",
            "the original leaf must still be reachable through the held parent"
        );
        assert!(
            selected.verify(&held, &key).is_err(),
            "a matching leaf cannot compensate for a moved parent"
        );
        Ok(())
    }
}
