//! The module aliases of a SvelteKit project: the keys of `kit.alias` in its `svelte.config.js`
//! (or `.mjs`, `.cjs`, `.ts`). `$lib`, `$app/*`, `$env/*` and `$service-worker` are built in and
//! are never packages (see [`is_builtin`]); a configured alias such as `'@utils/*': 'src/utils/*'`
//! is read from the config text, as the other tool configs are.
//!
//! shortcut: the keys are read from the first `alias: { ... }` object of the config by text, so an
//! alias object built by a call or spread from another file is missed.

use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::Builtin;

/// The config file names of a SvelteKit project.
pub const CONFIG_NAMES: [&str; 4] = ["svelte.config.js", "svelte.config.mjs", "svelte.config.cjs", "svelte.config.ts"];

/// The body of the first `alias: { ... }` object, which holds no nested braces.
static ALIAS_OBJECT: LazyLock<Builtin> = LazyLock::new(|| Builtin::new("\\balias\\s*:\\s*\\{([^{}]*)\\}"));
/// A key of that object: a quoted string or an identifier, followed by a colon.
static KEY: LazyLock<Builtin> =
    LazyLock::new(|| Builtin::new("(?:^|[,{\\s])(?:[\"']([^\"']+)[\"']|([A-Za-z_$][\\w$]*))\\s*:"));

/// The alias names of a `svelte.config` text, without a trailing `/*`.
#[must_use]
pub fn alias_names(text: &str) -> BTreeSet<String> {
    let Some(body) = ALIAS_OBJECT.captures(text).map(|found| found.text(1).to_owned()) else {
        return BTreeSet::new();
    };
    KEY.captures_all(&body)
        .iter()
        .map(|found| if found.text(1).is_empty() { found.text(2) } else { found.text(1) })
        .map(|key| key.trim_end_matches('*').trim_end_matches('/').to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

/// Whether `specifier` is `alias` or a path below it.
#[must_use]
pub fn uses_alias(specifier: &str, alias: &str) -> bool {
    specifier == alias || specifier.strip_prefix(alias).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether a specifier names one of the modules SvelteKit provides: `$lib`, `$app/...`, `$env/...`
/// and `$service-worker`. A `$` cannot start the name of an npm package (the registry accepts only
/// names that are URL-safe, and `$` is not), so such a specifier is never a package; it is
/// recognised in every project, with or without `@sveltejs/kit`.
#[must_use]
pub fn is_builtin(specifier: &str) -> bool {
    specifier.starts_with('$')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_of_the_alias_object_lose_their_wildcard() {
        let text = "const config = { kit: { alias: { '$components': 'src/components', \"@utils/*\": 'src/utils/*', data: 'src/data' } } };";
        let names = alias_names(text);
        assert_eq!(names, ["$components", "@utils", "data"].map(str::to_owned).into());
    }

    #[test]
    fn a_config_without_an_alias_object_has_no_names() {
        assert!(alias_names("export default { kit: {} };").is_empty());
    }

    #[test]
    fn an_alias_matches_itself_and_its_paths_only() {
        assert!(uses_alias("@utils", "@utils") && uses_alias("@utils/a/b", "@utils"));
        assert!(!uses_alias("@utils-extra/a", "@utils"));
    }

    #[test]
    fn a_dollar_specifier_is_built_in() {
        assert!(is_builtin("$lib") && is_builtin("$app/stores") && !is_builtin("left-pad"));
    }
}
