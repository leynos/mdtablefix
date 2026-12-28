//! Render native configuration paths before the loader can convert them lossily.

use std::fmt;

use mdtablefix::report::escape_path;
use ortho_config::OrthoError;

/// A display adapter for the binary's merge diagnostic.
///
/// Preserve the loader's numbering and parser explanations. For example, a
/// newline in a path becomes a literal `\n` even inside a group of errors.
pub(super) struct LoaderError<'a>(pub(super) &'a OrthoError);

impl fmt::Display for LoaderError<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            OrthoError::File { path, source } => {
                write!(
                    f,
                    "Configuration file error in '{}': {source}",
                    escape_path(path)
                )
            }
            OrthoError::Aggregate(errors) => {
                write!(f, "multiple configuration errors:")?;
                for (index, error) in errors.iter().enumerate() {
                    write!(f, "\n{}: {}", index + 1, LoaderError(error))?;
                }
                Ok(())
            }
            other => fmt::Display::fmt(other, f),
        }
    }
}
