//! The globals of a JavaScript runtime that the project configs declare for the files under them:
//! a Deno config (`deno.json`, or a config whose `lib` holds `deno.ns`) declares `Deno`, and a
//! `tsconfig` whose `types` hold the Bun type package declares `Bun`. A `tsconfig` whose `types`
//! hold the Cloudflare Workers type package, or a `package.json` that depends on it, declares
//! `WebSocketPair` and `HTMLRewriter`. The nearest folder up the
//! path that declares any runtime decides, so the files of a project with no such config still
//! report the name.

use crate::domain::dependency::tsconfig_text;
use crate::domain::project::manifest::{Member, Value};
use std::collections::{BTreeMap, BTreeSet};

const DENO: &str = "Deno";
const BUN: &str = "Bun";
const BUN_TYPES: [&str; 3] = ["bun", "bun-types", "@types/bun"];
const WORKERS_TYPES: &str = "@cloudflare/workers-types";
/// The globals the Cloudflare Workers runtime API documentation lists outside the web standards.
const WORKERS: [&str; 2] = ["HTMLRewriter", "WebSocketPair"];

/// The runtime globals each folder declares, by project-relative folder (`""` is the root).
#[derive(Clone, Debug, Default)]
pub struct RuntimeGlobals {
    folders: BTreeMap<String, BTreeSet<&'static str>>,
}

impl RuntimeGlobals {
    /// What the configs among `files` declare, by their project-relative paths.
    #[must_use]
    pub fn read(files: &BTreeMap<String, String>) -> Self {
        let mut folders: BTreeMap<String, BTreeSet<&'static str>> = BTreeMap::new();
        for (path, text) in files {
            let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
            let names = declared(name, text);
            if !names.is_empty() {
                folders.entry(folder.to_owned()).or_default().extend(names);
            }
        }
        Self { folders }
    }

    /// The runtime globals of the file at `path`: those of the nearest folder that declares any.
    #[must_use]
    pub fn of(&self, path: &str) -> BTreeSet<&'static str> {
        nearest(&self.folders, path).cloned().unwrap_or_default()
    }

    /// Text that changes when what a folder declares does.
    #[must_use]
    pub fn digest(&self) -> String {
        self.folders
            .iter()
            .map(|(folder, names)| format!("{folder}={}", names.iter().copied().collect::<Vec<_>>().join(",")))
            .collect::<Vec<_>>()
            .join(";")
    }
}

/// What the nearest folder up the path of the file at `path` holds in `folders`.
pub(super) fn nearest<'f, T>(folders: &'f BTreeMap<String, T>, path: &str) -> Option<&'f T> {
    let mut folder = path.rsplit_once('/').map_or("", |(parent, _)| parent);
    loop {
        if let Some(found) = folders.get(folder) {
            return Some(found);
        }
        match folder.rsplit_once('/') {
            Some((parent, _)) => folder = parent,
            None if folder.is_empty() => return None,
            None => folder = "",
        }
    }
}

fn declared(name: &str, text: &str) -> BTreeSet<&'static str> {
    let deno_config = name == "deno.json" || name == "deno.jsonc";
    let readable = deno_config
        || (name.starts_with("tsconfig") || name.starts_with("deno.")) && name.ends_with(".json");
    let mut names = BTreeSet::new();
    if name == "package.json" {
        return workers_dependency(text).into_iter().flatten().collect();
    }
    if deno_config {
        names.insert(DENO);
    }
    let Some(config) = readable.then(|| tsconfig_text::parse(text)).flatten() else {
        return names;
    };
    let options = config.entries("compilerOptions");
    if strings(options, "lib").iter().any(|lib| lib.to_ascii_lowercase().starts_with("deno.")) {
        names.insert(DENO);
    }
    if strings(options, "types").iter().any(|ty| BUN_TYPES.contains(&ty.as_str())) {
        names.insert(BUN);
    }
    if strings(options, "types").iter().any(|ty| is_workers_types(ty)) {
        names.extend(WORKERS);
    }
    names
}

fn is_workers_types(name: &str) -> bool {
    name == WORKERS_TYPES || name.strip_prefix(WORKERS_TYPES).is_some_and(|rest| rest.starts_with('/'))
}

/// The Workers globals when the manifest depends on the Workers type package.
fn workers_dependency(text: &str) -> Option<[&'static str; 2]> {
    let config = tsconfig_text::parse(text)?;
    ["dependencies", "devDependencies"]
        .iter()
        .any(|section| config.entries(section).iter().any(|member| member.key == WORKERS_TYPES))
        .then_some(WORKERS)
}

fn strings(options: &[Member], key: &str) -> Vec<String> {
    match options.iter().find(|member| member.key == key).map(|member| &member.value) {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Value::Text(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(rows: &[(&str, &str)]) -> BTreeMap<String, String> {
        rows.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()
    }

    #[test]
    fn the_nearest_folder_that_declares_a_runtime_decides() {
        let globals = RuntimeGlobals::read(&files(&[
            ("deno/deno.json", "{}"),
            ("bun/tsconfig.json", r#"{ "compilerOptions": { "types": ["bun-types"] } } // c"#),
            ("node/tsconfig.json", r#"{ "compilerOptions": { "types": ["node"] } }"#),
            ("deno/web/deno.alt.json", r#"{ "compilerOptions": { "lib": ["deno.ns", "dom"] } }"#),
        ]));
        assert_eq!(globals.of("deno/src/a.ts"), BTreeSet::from(["Deno"]));
        assert_eq!(globals.of("bun/tests/a.ts"), BTreeSet::from(["Bun"]));
        assert_eq!(globals.of("deno/web/x/a.ts"), BTreeSet::from(["Deno"]));
        assert!(globals.of("node/src/a.ts").is_empty());
        assert!(globals.of("a.ts").is_empty());
    }

    #[test]
    fn the_workers_type_package_declares_the_workers_globals_for_the_files_under_it() {
        let globals = RuntimeGlobals::read(&files(&[
            ("a/tsconfig.json", r#"{ "compilerOptions": { "types": ["@cloudflare/workers-types/2023-07-01"] } }"#),
            ("b/package.json", r#"{ "devDependencies": { "@cloudflare/workers-types": "^4" } }"#),
            ("c/package.json", r#"{ "dependencies": { "hono": "^4" } }"#),
            ("d/tsconfig.json", r#"{ "compilerOptions": { "types": ["@cloudflare/workers-types-extra"] } }"#),
        ]));
        let expected = BTreeSet::from(["HTMLRewriter", "WebSocketPair"]);
        assert_eq!(globals.of("a/src/x.ts"), expected);
        assert_eq!(globals.of("b/src/x.ts"), expected);
        assert!(globals.of("c/src/x.ts").is_empty());
        assert!(globals.of("d/src/x.ts").is_empty());
    }
}
