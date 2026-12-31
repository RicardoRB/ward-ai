//! The entry points of a project: the files its manifests name, and by convention the index, test
//! and config files. Unused-file and unused-export reports skip them.

use super::build_output;
use super::manifests::{Manifest, by_directory};
use super::tool_commands;
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::sync::LazyLock;
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::rule::ProjectFiles;

const ENTRY_FIELDS: [&str; 6] = ["main", "module", "types", "typings", "bin", "exports"];
const WILDCARD: char = '*';
const INDEX_HTML: &str = "index.html";
static SCRIPT_SOURCE: LazyLock<Builtin> = LazyLock::new(|| {
    Builtin::new("<script[^>]*\\ssrc\\s*=\\s*[\"']([^\"']+)[\"']")
});

pub(super) const SOURCE_EXTENSIONS: [&str; 8] = ["ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "cts"];
const ROLES: [&str; 3] = ["test", "spec", "config"];
const INDEX: &str = "index";
/// The files knip takes as entries by their name at the root and in `src` of a package.
const PACKAGE_ENTRIES: [&str; 2] = ["main", "cli"];
const SOURCE_FOLDER: &str = "src";

/// The project files that are entry points: the manifest fields that name a file (main, module,
/// types, bin, exports), or the source it is built from when it is in a build folder, the source files that a script, a `ward.toml` gate command or a README
/// code block names, resolved from the manifest's directory, the files that a `tsconfig` named by a
/// command lists, the files beside a script that waits for its input file, the config files of the tools the project uses, the
/// scripts the root `index.html` loads, and by convention an index file, a test or a config file.
#[must_use]
pub fn entry_paths(files: &ProjectFiles, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let mut entries = conventional_entries(paths);
    entries.extend(index_html_entries(files, paths));
    let manifests = by_directory(files);
    let mut commands = tool_commands::of(files, manifests.values());
    commands.extend(tool_commands::workflow_commands(files));
    let mut seeds = commands.clone();
    seeds.extend(tool_commands::documented(files));
    commands.extend(tool_commands::shell_commands(&seeds, files));
    entries.extend(tool_commands::sources(&commands, paths));
    entries.extend(tool_commands::test_folders(&commands, paths));
    entries.extend(tool_commands::documented_sources(files, paths));
    entries.extend(tool_commands::compiled_sources(&commands, files, paths));
    entries.extend(tool_commands::open_inputs(&commands, paths));
    entries.extend(tool_commands::tool_configs(&commands, manifests.values(), paths));
    entries.extend(package_entries(manifests.keys(), paths));
    for owner in manifests.values() {
        entries.extend(field_entries(owner, files, paths));
    }
    entries
}

/// `main` and `cli` source files at the root or in `src` of the project or of a package.
fn package_entries<'d>(packages: impl Iterator<Item = &'d String>, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let mut folders = BTreeSet::from([String::new(), SOURCE_FOLDER.to_owned()]);
    for directory in packages {
        folders.insert(directory.clone());
        folders.insert(resolve_from(directory, SOURCE_FOLDER));
    }
    let named = |path: &&String| {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        let source = name.rsplit_once('.').is_some_and(|(stem, extension)| PACKAGE_ENTRIES.contains(&stem) && SOURCE_EXTENSIONS.contains(&extension));
        source && folders.contains(folder)
    };
    paths.iter().filter(named).cloned().collect()
}

/// The scripts that the root `index.html` loads, as Vite's entries: a script whose source is a
/// project file, with a leading `/` naming the project root.
fn index_html_entries(files: &ProjectFiles, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let Some(html) = files.text(INDEX_HTML) else {
        return BTreeSet::new();
    };
    SCRIPT_SOURCE
        .captures_all(html)
        .iter()
        .map(|found| {
            let source = found.text(1);
            resolve_from("", source.strip_prefix('/').unwrap_or(source))
        })
        .filter(|path| paths.contains(path))
        .collect()
}

/// The files that a manifest's entry fields name.
fn field_entries(owner: &Manifest, files: &ProjectFiles, paths: &BTreeSet<String>) -> BTreeSet<String> {
    let mut entries = BTreeSet::new();
    // The tsconfigs are read only for a target that names no file.
    let outputs = OnceCell::new();
    for field in ENTRY_FIELDS {
        let Some(member) = owner.manifest.member(field) else { continue };
        for text in member.value.text_leaves() {
            let target = resolve_from(&owner.directory, &text);
            let mut named = named_by(&target, paths);
            if named.is_empty() {
                named = build_output::sources(outputs.get_or_init(|| build_output::of(files, &owner.directory)), &target, paths);
            }
            entries.extend(named);
        }
    }
    entries
}

/// The files of `paths` that `target`, a path or a wildcard, names.
pub(crate) fn named_by(target: &str, paths: &BTreeSet<String>) -> BTreeSet<String> {
    if target.contains(WILDCARD) {
        paths.iter().filter(|path| wildcard_matches(target, path)).cloned().collect()
    } else {
        paths.get(target).cloned().into_iter().collect()
    }
}

/// Whether `path` matches a wildcard target, where `*` matches any text.
pub(super) fn wildcard_matches(pattern: &str, path: &str) -> bool {
    let parts: Vec<&str> = pattern.split(WILDCARD).collect();
    let Some((first, rest)) = parts.split_first() else {
        return false;
    };
    let Some(mut remaining) = path.strip_prefix(first) else {
        return false;
    };
    let Some((last, middle)) = rest.split_last() else {
        return remaining.is_empty();
    };
    for part in middle {
        match remaining.find(part) {
            Some(at) => remaining = &remaining[at + part.len()..],
            None => return false,
        }
    }
    remaining.len() >= last.len() && remaining.ends_with(last)
}

/// The project-relative path of `value` written relative to `directory`, with `.` and `..`
/// segments folded. A value that climbs out of the project is kept as written.
#[must_use]
pub fn resolve_from(directory: &str, value: &str) -> String {
    let mut segments: Vec<&str> = Vec::new();
    for part in directory.split('/').chain(value.split('/')) {
        match part {
            ".." => {
                if segments.pop().is_none() {
                    return if directory.is_empty() {
                        value.to_owned()
                    } else {
                        format!("{directory}/{value}")
                    };
                }
            }
            "" | "." => {}
            _ => segments.push(part),
        }
    }
    segments.join("/")
}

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
    fn manifest_fields_scripts_and_index_html_name_entries() {
        let texts = [
            (
                "package.json",
                r#"{"main": "./src/main.ts", "scripts": {"start": "node bin/run.js"}}"#,
            ),
            ("pkg/package.json", r#"{"exports": {"./*": "./lib/*.ts"}}"#),
            (
                "index.html",
                r#"<script type="module" src="/web/app.ts"></script>"#,
            ),
        ];
        let files = ProjectFiles::new(
            texts
                .iter()
                .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
                .collect(),
        );
        let paths: BTreeSet<String> = [
            "src/main.ts",
            "bin/run.js",
            "pkg/lib/a.ts",
            "pkg/lib/b.js",
            "web/app.ts",
            "other.ts",
        ]
        .into_iter()
        .map(str::to_owned)
        .collect();
        let entries: Vec<String> = entry_paths(&files, &paths).into_iter().collect();
        assert_eq!(
            entries,
            ["bin/run.js", "pkg/lib/a.ts", "src/main.ts", "web/app.ts"]
        );
        assert!(
            wildcard_matches("a*b*c", "aXbYc")
                && !wildcard_matches("a*b", "ab/c")
                && wildcard_matches("a*", "a")
        );
        assert!(!wildcard_matches("ab*ba", "aba"));
    }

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
