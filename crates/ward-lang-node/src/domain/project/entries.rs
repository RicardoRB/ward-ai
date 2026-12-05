//! The entry points of a project that the file paths alone name: by convention an index file, a
//! test or a config file.

use std::collections::BTreeSet;

const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts"];
const ROLES: [&str; 3] = ["test", "spec", "config"];
const INDEX: &str = "index";

/// The paths among `paths` that are entry points by convention.
#[must_use]
pub fn conventional_entries<'p>(paths: impl IntoIterator<Item = &'p String>) -> BTreeSet<String> {
    paths
        .into_iter()
        .filter(|path| is_conventional_entry(path))
        .cloned()
        .collect()
}

/// Whether `path` is an `index` source file, or a source file named `*.test.*`, `*.spec.*` or
/// `*.config.*`.
#[must_use]
pub fn is_conventional_entry(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let Some((stem, extension)) = name.rsplit_once('.') else {
        return false;
    };
    if !SOURCE_EXTENSIONS.contains(&extension) {
        return false;
    }
    stem == INDEX
        || stem
            .rsplit_once('.')
            .is_some_and(|(_, role)| ROLES.contains(&role))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_test_spec_and_config_files_are_entries() {
        assert!(is_conventional_entry("index.ts"));
        assert!(is_conventional_entry("src/index.mjs"));
        assert!(is_conventional_entry("src/a.test.tsx"));
        assert!(is_conventional_entry("vitest.config.ts"));
        assert!(!is_conventional_entry("src/myindex.ts"));
        assert!(!is_conventional_entry("index.json"));
        assert!(!is_conventional_entry("violating.ts"));
    }
}
