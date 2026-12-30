//! Resolves one module specifier to a project file: a relative path, then the nearest TypeScript
//! config's `paths` and `baseUrl`, then a workspace package by its `exports` or entry fields. A
//! built-in module or an external package resolves to nothing.

use super::layout::{ExportEntry, NodePackage, NodeProjectLayout, NodeTsConfig};
use crate::domain::project::paths::{file, join, parent};

const SEPARATOR: char = '/';
const WILDCARD: &str = "*";
const NODE_PREFIX: &str = "node:";
const SCOPE: &str = "@";
const DOT: &str = ".";
const REQUIRE: &str = "require";
const IMPORT_CONDITIONS: [&str; 3] = ["types", "import", "default"];
const REQUIRE_CONDITIONS: [&str; 3] = ["types", "require", "default"];
const BUILT_INS: [&str; 42] = [
    "assert", "async_hooks", "buffer", "child_process", "cluster", "console", "constants", "crypto",
    "dgram", "diagnostics_channel", "dns", "domain", "events", "fs", "http", "http2", "https",
    "inspector", "module", "net", "os", "path", "perf_hooks", "process", "punycode", "querystring",
    "readline", "repl", "stream", "string_decoder", "sys", "timers", "tls", "trace_events", "tty",
    "url", "util", "v8", "vm", "wasi", "worker_threads", "zlib",
];

/// A recorded reference split into its kind and its specifier, none for an unknown kind.
pub fn parse(recorded: &str) -> Option<(&str, &str)> {
    recorded.split_once(':').filter(|(kind, _)| ["static", "type", REQUIRE, "dynamic"].contains(kind))
}

/// The project file that `specifier`, written in `from` with reference kind `kind`, names.
pub fn resolve(layout: &NodeProjectLayout, from: &str, kind: &str, specifier: &str) -> Option<String> {
    if is_relative(specifier) {
        return join(parent(from), specifier).and_then(|base| file(&layout.files, &base));
    }
    let first = specifier.split(SEPARATOR).next().unwrap_or_default();
    if specifier.starts_with(NODE_PREFIX) || BUILT_INS.contains(&first) {
        return None;
    }
    via_tsconfig(layout, from, specifier).or_else(|| via_package(layout, kind == REQUIRE, specifier))
}

/// Whether the nearest config of `from` has a `paths` pattern that matches `specifier`, whether or
/// not a file exists behind it. A pattern that is only wildcards matches every package, so it is no
/// alias.
#[must_use]
pub fn declares_alias(layout: &NodeProjectLayout, from: &str, specifier: &str) -> bool {
    nearest(layout, parent(from)).is_some_and(|config| {
        config
            .paths
            .iter()
            .filter(|(pattern, _)| !pattern.replace(WILDCARD, "").is_empty())
            .any(|(pattern, _)| capture(pattern, specifier).is_some())
    })
}

/// Whether an element read by index in `from` may be `undefined`: its nearest config sets
/// `noUncheckedIndexedAccess`.
#[must_use]
pub fn index_may_be_undefined(layout: &NodeProjectLayout, from: &str) -> bool {
    nearest(layout, parent(from)).and_then(|config| config.unchecked_index).unwrap_or(false)
}

/// Whether `bind`, `call` and `apply` of a function give `any` in `from`: its nearest config is
/// known to have `strictBindCallApply` off.
#[must_use]
pub fn bind_gives_any(layout: &NodeProjectLayout, from: &str) -> bool {
    nearest(layout, parent(from)).and_then(|config| config.strict_bind) == Some(false)
}

fn is_relative(specifier: &str) -> bool {
    specifier.starts_with("./") || specifier.starts_with("../") || specifier == "." || specifier == ".."
}

fn via_tsconfig(layout: &NodeProjectLayout, from: &str, specifier: &str) -> Option<String> {
    let config = nearest(layout, parent(from))?;
    let mapped = via_paths(layout, config, specifier);
    if mapped.is_some() {
        return mapped;
    }
    let base_url = config.base_url.as_deref()?;
    join(base_url, specifier).and_then(|base| file(&layout.files, &base))
}

/// The targets of the `paths` pattern that matches best: an exact pattern, else the one whose
/// wildcard comes latest; the first target that names a file wins.
fn via_paths(layout: &NodeProjectLayout, config: &NodeTsConfig, specifier: &str) -> Option<String> {
    let mut best: Option<(&[String], String, usize)> = None;
    for (pattern, targets) in &config.paths {
        let score = pattern.find(WILDCARD).unwrap_or(usize::MAX);
        if let Some(found) = capture(pattern, specifier)
            && best.as_ref().is_none_or(|(_, _, best_score)| score > *best_score)
        {
            best = Some((targets, found, score));
        }
    }
    let (targets, captured, _) = best?;
    let base = config.paths_base.as_deref()?;
    targets
        .iter()
        .find_map(|target| join(base, &target.replace(WILDCARD, &captured)).and_then(|path| file(&layout.files, &path)))
}

/// What the wildcard of `pattern` captures in `specifier`: empty for an exact match.
fn capture(pattern: &str, specifier: &str) -> Option<String> {
    let Some((prefix, suffix)) = pattern.split_once(WILDCARD) else {
        return (pattern == specifier).then(String::new);
    };
    let matches = specifier.len() >= prefix.len() + suffix.len() && specifier.starts_with(prefix) && specifier.ends_with(suffix);
    matches.then(|| specifier[prefix.len()..specifier.len() - suffix.len()].to_owned())
}

fn nearest<'l>(layout: &'l NodeProjectLayout, directory: &str) -> Option<&'l NodeTsConfig> {
    let covers = |outer: &str| outer.is_empty() || outer == directory || directory.starts_with(&format!("{outer}/"));
    // The first of the longest, as 0.12.x keeps the first config of a length.
    layout.tsconfigs.iter().filter(|config| covers(&config.directory)).fold(None, |best: Option<&NodeTsConfig>, config| match best {
        Some(kept) if kept.directory.len() >= config.directory.len() => Some(kept),
        _ => Some(config),
    })
}

fn via_package(layout: &NodeProjectLayout, require: bool, specifier: &str) -> Option<String> {
    let segments = if specifier.starts_with(SCOPE) { 2 } else { 1 };
    let parts: Vec<&str> = specifier.splitn(segments + 1, SEPARATOR).collect();
    if parts.len() < segments {
        return None;
    }
    let name = parts[..segments].join("/");
    let rest = parts.get(segments).copied().unwrap_or_default();
    let package = layout.packages.iter().find(|package| package.name == name)?;
    if !package.exports.is_empty() {
        return via_exports(layout, package, rest, require);
    }
    if !rest.is_empty() {
        return join(&package.directory, rest).and_then(|base| file(&layout.files, &base));
    }
    [&package.types, &package.module, &package.main]
        .into_iter()
        .flatten()
        .filter(|field| !field.is_empty())
        .find_map(|field| join(&package.directory, field).and_then(|base| file(&layout.files, &base)))
        .or_else(|| join(&package.directory, "index").and_then(|base| file(&layout.files, &base)))
}

fn via_exports(layout: &NodeProjectLayout, package: &NodePackage, rest: &str, require: bool) -> Option<String> {
    let subpath = if rest.is_empty() { DOT.to_owned() } else { format!("{DOT}/{rest}") };
    let active: &[&str] = if require { &REQUIRE_CONDITIONS } else { &IMPORT_CONDITIONS };
    let (entries, captured) = entries_for(&package.exports, &subpath)?;
    let entry = entries.iter().find(|entry| entry.conditions.iter().all(|condition| active.contains(&condition.as_str())))?;
    join(&package.directory, &entry.target.replace(WILDCARD, &captured)).filter(|path| layout.files.contains(path))
}

/// The entries of `subpath`: its own key, else the pattern whose wildcard comes latest.
fn entries_for<'p>(exports: &'p [(String, Vec<ExportEntry>)], subpath: &str) -> Option<(&'p [ExportEntry], String)> {
    if let Some((_, entries)) = exports.iter().find(|(key, _)| key == subpath) {
        return Some((entries, String::new()));
    }
    let wildcard = |key: &str| key.find(WILDCARD).map_or(-1, |at| isize::try_from(at).unwrap_or(isize::MAX));
    let mut best: Option<(&str, &[ExportEntry], String)> = None;
    for (key, entries) in exports {
        if let Some(found) = capture(key, subpath)
            && best.as_ref().is_none_or(|(kept, _, _)| wildcard(key) > wildcard(kept))
        {
            best = Some((key, entries, found));
        }
    }
    best.map(|(_, entries, found)| (entries, found))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> NodeProjectLayout {
        NodeProjectLayout {
            files: ["src/a.ts", "src/lib/b.ts", "packages/ui/src/index.ts", "packages/ui/src/button.ts", "packages/old/lib/main.js", "web/src/c.ts"]
                .into_iter()
                .map(str::to_owned)
                .collect(),
            tsconfigs: vec![
                NodeTsConfig { directory: String::new(), base_url: Some("src".to_owned()), paths_base: Some("src".to_owned()), paths: vec![("@lib/*".to_owned(), vec!["lib/*".to_owned()])], ..NodeTsConfig::default() },
                NodeTsConfig { directory: "web".to_owned(), ..NodeTsConfig::default() },
            ],
            packages: vec![
                NodePackage {
                    name: "@acme/ui".to_owned(),
                    directory: "packages/ui".to_owned(),
                    exports: vec![
                        (".".to_owned(), vec![ExportEntry { conditions: vec!["import".to_owned()], target: "./src/index.ts".to_owned() }]),
                        ("./*".to_owned(), vec![ExportEntry { conditions: vec!["require".to_owned()], target: "./src/*.ts".to_owned() }]),
                    ],
                    ..NodePackage::default()
                },
                NodePackage { name: "old".to_owned(), directory: "packages/old".to_owned(), main: Some("lib/main.js".to_owned()), ..NodePackage::default() },
            ],
        }
    }

    #[test]
    fn specifiers_resolve_through_paths_base_url_and_packages() {
        let layout = layout();
        let at = |from: &str, kind: &str, specifier: &str| resolve(&layout, from, kind, specifier);
        assert_eq!(at("src/x.ts", "static", "@lib/b"), Some("src/lib/b.ts".to_owned()));
        assert_eq!(at("src/x.ts", "static", "a"), Some("src/a.ts".to_owned()));
        assert_eq!(at("web/src/x.ts", "static", "a"), None, "the nearer config has no baseUrl");
        assert_eq!(at("src/x.ts", "static", "@acme/ui"), Some("packages/ui/src/index.ts".to_owned()));
        assert_eq!(at("src/x.ts", "static", "@acme/ui/button"), None, "the pattern only serves require");
        assert_eq!(at("src/x.ts", "require", "@acme/ui/button"), Some("packages/ui/src/button.ts".to_owned()));
        assert_eq!(at("src/x.ts", "static", "old"), Some("packages/old/lib/main.js".to_owned()));
        assert_eq!(at("src/x.ts", "static", "fs/promises"), None);
        assert_eq!(at("src/x.ts", "static", "node:fs"), None);
        assert_eq!(parse("type:./a"), Some(("type", "./a")));
        assert_eq!(parse("other:./a"), None);
    }
}
