//! Parsing the extension list a configuration source supplied.
//!
//! A configured `md_exts` did not pass through clap's `value_parser`, so it is
//! parsed here with the same function the command line uses. The validator is
//! split from `src/config.rs` because the resolution logic and this check read
//! better apart, and because the production module sits at its line limit.
//!
//! Declared only from `src/config.rs`, so it belongs to the binary: neither
//! `src/lib.rs` nor the reusable library names it.

use super::{ConfigError, schema::ConfigFile};
use crate::{
    command::Cli,
    select::extensions::{ExtensionFilter, parse_extension},
};

/// The extension filter configuration supplied, or the command line's.
///
/// Configuration values did not pass through clap's `value_parser`, so they are
/// parsed here with the same function. A rejected value names the key rather
/// than silently narrowing the selection.
///
/// An empty list is rejected for the reason [`parse_extension`] refuses an
/// empty value: a filter that matches nothing selects nothing, and a `--git`
/// run would then report an empty selection the user could not explain from the
/// file they wrote. The command line cannot reach the state — `--md-exts`
/// requires at least one value — so this is the one path where the guard is
/// needed.
pub(super) fn filter(config: &ConfigFile, cli: &Cli) -> Result<ExtensionFilter, ConfigError> {
    let Some(values) = config.md_exts.as_deref() else {
        return Ok(cli.extensions());
    };
    if values.is_empty() {
        return Err(ConfigError::InvalidValue {
            key: String::from("md_exts"),
            message: String::from("the extension list must name at least one extension"),
        });
    }

    values
        .iter()
        .map(|value| {
            parse_extension(value).map_err(|error| ConfigError::InvalidValue {
                key: String::from("md_exts"),
                message: error.to_string(),
            })
        })
        .collect()
}
