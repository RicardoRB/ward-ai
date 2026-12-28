//! The sources of what a package publishes from its build folder: the `outDir` and the
//! `declarationDir` of the package's tsconfigs stand for their `rootDir`, so `./dist/a.js` is built
//! from `src/a.ts`. A relative `extends` is followed; without `rootDir` the folder that the
//! `include` patterns share is tried, then the folder of the config. What the config leaves out
//! with `exclude` is built into nothing.
//!
//! shortcut: the build folder of a tool that no tsconfig names is not mapped; upgrade by reading
//! the config of that tool.

use super::entries::{SOURCE_EXTENSIONS, wildcard_matches};
use super::implicit::is_tsconfig;
use super::jsonc;
use super::manifest::{NodeManifest, Value};
use super::manifests::directory_of;
use super::paths::join;
use std::collections::BTreeSet;
use ward_analysis_engine::domain::rule::ProjectFiles;

const MAX_EXTENDS_DEPTH: usize = 10;
const JSON_SUFFIX: &str = ".json";

/// The extensions a build writes, each with those of the sources it is written from. A declaration
/// extension comes before the extension it ends with.
const BUILT: [(&str, &[&str]); 7] = [
    (".d.ts", &["ts", "tsx", "js", "jsx"]),
    (".d.mts", &["mts", "mjs"]),
    (".d.cts", &["cts", "cjs"]),
    (".js", &["ts", "tsx", "js", "jsx"]),
    (".jsx", &["tsx", "jsx"]),
    (".mjs", &["mts", "mjs"]),
    (".cjs", &["cts", "cjs"]),
];

/// A build folder, and the folders it can be built from, the likeliest first.
pub struct BuildOutput {
    folder: String,
    roots: Vec<String>,
    excluded: Vec<String>,
}

/// The folders that one tsconfig, with what it extends, writes and reads.
#[derive(Default)]
struct Folders {
    out: Option<String>,
    declarations: Option<String>,
    root: Option<String>,
    included: Option<Vec<String>>,
    excluded: Option<Vec<String>>,
}

/// The build folders of the tsconfigs in `directory`.
#[must_use]
pub fn of(files: &ProjectFiles, directory: &str) -> Vec<BuildOutput> {
    files
        .paths()
        .filter(|path| directory_of(path) == directory && is_tsconfig(path.rsplit('/').next().unwrap_or(path)))
        .flat_map(|path| outputs(files, path))
        .collect()
}

fn outputs(files: &ProjectFiles, config: &str) -> Vec<BuildOutput> {
    let folders = load(files, config, 0);
    let roots: Vec<String> = match &folders.root {
        Some(root) => vec![root.clone()],
        None => folders
            .included
            .as_deref()
            .and_then(shared_folder)
            .into_iter()
            .chain([directory_of(config).to_owned()])
            .collect(),
    };
    [folders.out, folders.declarations]
        .into_iter()
        .flatten()
        .filter(|folder| !folder.is_empty())
        .map(|folder| BuildOutput { folder, roots: roots.clone(), excluded: folders.excluded.clone().unwrap_or_default() })
        .collect()
}

/// The folders of `config`, its own values over those of the configs it extends.
fn load(files: &ProjectFiles, config: &str, depth: usize) -> Folders {
    let Some(json) = files.text(config).and_then(jsonc::parse) else {
        return Folders::default();
    };
    let directory = directory_of(config);
    let mut folders = inherited(files, directory, &json, depth);
    let options = match json.member("compilerOptions").map(|member| &member.value) {
        Some(Value::Object(members)) => members.as_slice(),
        _ => &[],
    };
    let option = |key: &str| match &options.iter().find(|member| member.key == key)?.value {
        Value::Text(text) => join(directory, text),
        _ => None,
    };
    folders.out = option("outDir").or(folders.out);
    folders.declarations = option("declarationDir").or(folders.declarations);
    folders.root = option("rootDir").or(folders.root);
    if json.member("include").is_some() {
        folders.included = Some(json.strings("include").iter().filter_map(|pattern| join(directory, literal_folder(pattern))).collect());
    }
    if json.member("exclude").is_some() {
        folders.excluded = Some(json.strings("exclude").iter().filter_map(|pattern| join(directory, &pattern.replace("**/", ""))).collect());
    }
    folders
}

fn inherited(files: &ProjectFiles, directory: &str, json: &NodeManifest, depth: usize) -> Folders {
    let extended = match json.member("extends").map(|member| &member.value) {
        Some(Value::Text(text)) => vec![text.clone()],
        _ => json.strings("extends"),
    };
    let mut folders = Folders::default();
    if depth >= MAX_EXTENDS_DEPTH {
        return folders;
    }
    for name in extended.iter().filter(|name| name.starts_with('.')) {
        let Some(mut path) = join(directory, name) else { continue };
        if !path.ends_with(JSON_SUFFIX) {
            path.push_str(JSON_SUFFIX);
        }
        let base = load(files, &path, depth + 1);
        folders.out = base.out.or(folders.out);
        folders.declarations = base.declarations.or(folders.declarations);
        folders.root = base.root.or(folders.root);
        folders.included = base.included.or(folders.included);
        folders.excluded = base.excluded.or(folders.excluded);
    }
    folders
}

/// The folders a pattern of `include` names before its first glob; the folder of a file.
fn literal_folder(pattern: &str) -> &str {
    let literal = pattern.find(['*', '?']).map_or(pattern, |glob| &pattern[..glob]);
    let is_file = SOURCE_EXTENSIONS.iter().any(|extension| literal.ends_with(&format!(".{extension}")));
    if is_file || literal.len() < pattern.len() {
        directory_of(literal)
    } else {
        literal
    }
}

/// The deepest folder that holds every one of `folders`.
fn shared_folder(folders: &[String]) -> Option<String> {
    let mut shared: Vec<&str> = folders.first()?.split('/').collect();
    for folder in &folders[1..] {
        let same = shared.iter().zip(folder.split('/')).take_while(|(left, right)| **left == *right).count();
        shared.truncate(same);
    }
    Some(shared.join("/"))
}

/// The sources among `paths` that the built file or wildcard `target` is written from.
#[must_use]
pub fn sources(outputs: &[BuildOutput], target: &str, paths: &BTreeSet<String>) -> BTreeSet<String> {
    outputs
        .iter()
        .flat_map(|output| {
            let rest = target.strip_prefix(&output.folder).and_then(|rest| rest.strip_prefix('/'));
            let built = rest.map_or_else(BTreeSet::new, |rest| built_from(&output.roots, rest, paths));
            built.into_iter().filter(|source| !is_excluded(source, &output.excluded))
        })
        .collect()
}

/// Whether a pattern of `exclude` names `source`: the file, a folder above it, or a glob of it,
/// where a `*` spans folders.
fn is_excluded(source: &str, patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| {
        let below = source.strip_prefix(pattern.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
        below || (pattern.contains('*') && wildcard_matches(pattern, source))
    })
}

/// The sources of `built`, a path inside a build folder, under the first root that has any.
fn built_from(roots: &[String], built: &str, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let (stem, extensions) = BUILT
        .iter()
        .find_map(|(extension, sources)| Some((built.strip_suffix(extension)?, *sources)))
        .unwrap_or((built, &SOURCE_EXTENSIONS));
    roots
        .iter()
        .map(|root| {
            let pattern = if root.is_empty() { stem.to_owned() } else { format!("{root}/{stem}") };
            paths
                .iter()
                .filter(|path| path.rsplit_once('.').is_some_and(|(name, extension)| extensions.contains(&extension) && wildcard_matches(&pattern, name)))
                .cloned()
                .collect::<BTreeSet<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapped(configs: &[(&str, &str)], target: &str) -> Vec<String> {
        let files = ProjectFiles::new(configs.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect());
        let paths: BTreeSet<String> = ["pkg/src/a.ts", "pkg/src/ui/b.tsx", "pkg/src/c.mts", "pkg/tools/d.ts"].map(str::to_owned).into();
        sources(&of(&files, "pkg"), target, &paths).into_iter().collect()
    }

    #[test]
    fn a_built_file_and_its_declarations_come_from_the_root_folder() {
        let configs = [("pkg/tsconfig.json", r#"{"compilerOptions": {"outDir": "./dist", "declarationDir": "types", "rootDir": "src"}}"#)];
        assert_eq!(mapped(&configs, "pkg/dist/a.js"), ["pkg/src/a.ts"]);
        assert_eq!(mapped(&configs, "pkg/types/a.d.ts"), ["pkg/src/a.ts"]);
        assert_eq!(mapped(&configs, "pkg/dist/c.mjs"), ["pkg/src/c.mts"]);
        assert_eq!(mapped(&configs, "pkg/dist/*.js"), ["pkg/src/a.ts", "pkg/src/ui/b.tsx"]);
        assert_eq!(mapped(&configs, "pkg/dist/ui/*"), ["pkg/src/ui/b.tsx"]);
        assert!(mapped(&configs, "pkg/build/a.js").is_empty());
        assert!(mapped(&configs, "pkg/dist/a.css").is_empty());
    }

    #[test]
    fn the_folders_come_from_an_extended_config_and_the_include_patterns() {
        let configs = [
            ("base.json", "{}"),
            ("tsconfig.base.json", r#"{"compilerOptions": {"outDir": "pkg/out"}}"#),
            ("pkg/tsconfig.build.json", r#"{"extends": "../tsconfig.base", "include": ["src/**/*.ts"]}"#),
        ];
        assert_eq!(mapped(&configs, "pkg/out/a.js"), ["pkg/src/a.ts"]);
        let whole = [("pkg/tsconfig.json", r#"{"compilerOptions": {"outDir": "lib"}}"#)];
        assert_eq!(mapped(&whole, "pkg/lib/tools/d.js"), ["pkg/tools/d.ts"]);
    }

    #[test]
    fn what_the_config_excludes_is_built_into_nothing() {
        let configs = [("pkg/tsconfig.json", r#"{"compilerOptions": {"outDir": "lib"}, "exclude": ["tools/**/*", "**/*.mts"]}"#)];
        assert_eq!(mapped(&configs, "pkg/lib/*.js"), ["pkg/src/a.ts", "pkg/src/ui/b.tsx"]);
    }
}
