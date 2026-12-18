//! The `[cache]` table of `ward.toml`: where the analysis cache lives and how big it may grow.

use crate::domain::config::{CacheSettings, WardError, DEFAULT_CACHE_MAX_SIZE_MIB};
use std::path::Path;
use toml::{Table, Value};

/// The `[cache]` table of `table`.
///
/// # Errors
/// Fails on a key that is not `directory` or `max-size-mib`, or a value of the wrong kind.
pub(super) fn parse(table: &Table, base: &Path) -> Result<CacheSettings, WardError> {
    let base = base.to_path_buf();
    let Some(value) = table.get("cache") else { return Ok(CacheSettings { base, ..CacheSettings::default() }) };
    let cache = value.as_table().ok_or_else(|| WardError::new("'cache' must be a table"))?;
    if let Some(name) = cache.keys().find(|name| !["directory", "max-size-mib"].contains(&name.as_str())) {
        return Err(WardError::new(format!("'cache.{name}' is not a key of this table. Supported keys: [directory, max-size-mib]")));
    }
    let directory = match cache.get("directory") {
        None => None,
        Some(Value::String(text)) if !text.trim().is_empty() => Some(text.clone()),
        Some(_) => return Err(WardError::new("'cache.directory' must be a non-blank string")),
    };
    let max_size_mib = match cache.get("max-size-mib") {
        None => DEFAULT_CACHE_MAX_SIZE_MIB,
        Some(Value::Integer(size)) => u64::try_from(*size).map_err(|_| size_error())?,
        Some(_) => return Err(size_error()),
    };
    Ok(CacheSettings { base, directory, max_size_mib })
}

fn size_error() -> WardError {
    WardError::new("'cache.max-size-mib' must be 0 (no limit) or a positive number")
}
