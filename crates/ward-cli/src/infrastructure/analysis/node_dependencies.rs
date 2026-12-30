//! The dependency analysis of TypeScript and JavaScript files: the layout the resolver needs is read
//! from the root and workspace `package.json` files and from the `tsconfig.json` of each source
//! directory, with its `extends` chain merged, as 0.12.x's `NodeLayouts` and `NodeTsConfigs` do.

use ward_analysis_engine::application::rule::ParseFaults;
use super::node_project_sources::WalkedSources;
use super::node_types::{DiskDeclarationCache, NodeFrontend};
use crate::application::analysis::DependencyAdapters;
use crate::infrastructure::project::node_workspace_members;
use serde_json::{Map, Value};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_lang_node::application::outside::ProjectResolution;
use ward_lang_node::domain::summary::KeyedNodeSummarizer;
use ward_lang_node::domain::dependency::{ExportEntry, NodePackage, NodeProjectLayout, NodeResolver, NodeTsConfig};

const PACKAGE_JSON: &str = "package.json";
const TSCONFIG: &str = "tsconfig.json";
const JSON_EXTENSION: &str = ".json";
const MAX_EXTENDS_DEPTH: usize = 10;

/// The TypeScript and JavaScript dependency support of a project.
#[derive(Default)]
pub struct NodeDependencyAdapters {
    faults: ParseFaults,
}

impl NodeDependencyAdapters {
    #[must_use]
    pub const fn new(faults: ParseFaults) -> Self {
        Self { faults }
    }
}

impl DependencyAdapters for NodeDependencyAdapters {
    /// What the layout reads; an `extends` base under another name is not one of them.
    fn configuration_files(&self) -> &'static [&'static str] {
        &[PACKAGE_JSON, TSCONFIG, "tsconfig.*.json", "pnpm-workspace.yaml"]
    }

    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport> {
        let files = node_files(units);
        if files.is_empty() {
            return Vec::new();
        }
        let resolver = Arc::new(ProjectResolution::new(
            NodeResolver::new(layout(root, files.clone())),
            files,
            Arc::new(WalkedSources::new(root)),
            self.faults.guard(Arc::new(NodeFrontend)),
            Arc::new(DiskDeclarationCache::under(root)),
        ));
        let summarizer = Arc::new(KeyedNodeSummarizer);
        [AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript]
            .into_iter()
            .map(|language| DependencySupport { language, summarizer: summarizer.clone(), resolver: resolver.clone() })
            .collect()
    }

    fn layout_digest(&self, root: &Path, units: &[SourceUnit]) -> String {
        let files = node_files(units);
        if files.is_empty() { String::new() } else { format!("{:?}", layout(root, files)) }
    }
}

fn node_files(units: &[SourceUnit]) -> BTreeSet<String> {
    units.iter().filter(|unit| matches!(unit.language(), AnalysisLanguage::TypeScript | AnalysisLanguage::JavaScript)).map(|unit| unit.path().to_owned()).collect()
}

/// The layout of the project at `root` made of `files`, as 0.12.x's `NodeLayouts.read` reads it.
pub(super) fn layout(root: &Path, files: BTreeSet<String>) -> NodeProjectLayout {
    let packages = packages(root);
    let tsconfigs = tsconfigs(root, &files, &packages);
    NodeProjectLayout { files, tsconfigs, packages }
}

fn packages(root: &Path) -> Vec<NodePackage> {
    let mut directories = Vec::new();
    if root.join(PACKAGE_JSON).is_file() {
        directories.push(root.to_path_buf());
    }
    directories.extend(node_workspace_members(root).into_iter().filter(|member| member != root));
    directories
        .iter()
        .filter_map(|directory| {
            let manifest = read(&directory.join(PACKAGE_JSON));
            let name = manifest.get("name")?.as_str()?.to_owned();
            Some(NodePackage {
                name,
                directory: relative(root, directory),
                exports: exports(manifest.get("exports")),
                types: text(&manifest, "types"),
                module: text(&manifest, "module"),
                main: text(&manifest, "main"),
            })
        })
        .collect()
}

fn text(object: &Map<String, Value>, key: &str) -> Option<String> {
    object.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// The `exports` field by subpath: a string or a map of conditions is the `.` subpath.
fn exports(field: Option<&Value>) -> Vec<(String, Vec<ExportEntry>)> {
    let mut exports = match field {
        Some(Value::String(target)) => vec![(".".to_owned(), vec![ExportEntry { conditions: Vec::new(), target: target.clone() }])],
        Some(Value::Object(map)) if map.keys().any(|key| key.starts_with('.')) => map.iter().map(|(key, value)| (key.clone(), entries(value, &[]))).collect(),
        Some(value @ Value::Object(_)) => vec![(".".to_owned(), entries(value, &[]))],
        _ => Vec::new(),
    };
    exports.retain(|(_, entries)| !entries.is_empty());
    exports
}

fn entries(value: &Value, conditions: &[String]) -> Vec<ExportEntry> {
    match value {
        Value::String(target) => vec![ExportEntry { conditions: conditions.to_vec(), target: target.clone() }],
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, nested)| {
                let chain: Vec<String> = conditions.iter().cloned().chain([key.clone()]).collect();
                entries(nested, &chain)
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The effective config of every source directory and its ancestors that holds a `tsconfig.json`.
fn tsconfigs(root: &Path, files: &BTreeSet<String>, packages: &[NodePackage]) -> Vec<NodeTsConfig> {
    let mut directories = BTreeSet::new();
    for path in files {
        let mut directory = parent(path);
        while directories.insert(directory.to_owned()) && !directory.is_empty() {
            directory = parent(directory);
        }
    }
    directories
        .into_iter()
        .filter_map(|directory| {
            let config = root.join(&directory).join(TSCONFIG);
            config.is_file().then(|| {
                let loaded = load(root, &config, packages, 0);
                let unchecked_index = loaded.unchecked_index.or_else(|| referenced_index_option(root, &config, packages));
                let strict_bind = bind_option(&loaded).or_else(|| referenced_bind_option(root, &config, packages));
                NodeTsConfig { directory, unchecked_index, strict_bind, ..loaded }
            })
        })
        .collect()
}

/// The configs that `config` references. The references of a referenced config are not followed.
fn referenced(root: &Path, config: &Path, packages: &[NodePackage]) -> Vec<NodeTsConfig> {
    let json = read(config);
    let references = json.get("references").and_then(Value::as_array);
    references
        .into_iter()
        .flatten()
        .filter_map(|reference| {
            let path = normalize(&directory_of(config).join(reference.get("path")?.as_str()?));
            let file = if path.is_dir() { path.join(TSCONFIG) } else { path };
            Some(load(root, &file, packages, 0))
        })
        .collect()
}

/// `noUncheckedIndexedAccess` of a config that leaves its files to those it references: on when one
/// of them sets it.
fn referenced_index_option(root: &Path, config: &Path, packages: &[NodePackage]) -> Option<bool> {
    referenced(root, config, packages).into_iter().filter_map(|referenced| referenced.unchecked_index).reduce(|one, other| one || other)
}

/// `strictBindCallApply` of one config with its bases: the option wins over `strict`.
fn bind_option(config: &NodeTsConfig) -> Option<bool> {
    config.strict_bind.or(config.strict)
}

/// `strictBindCallApply` of a config that leaves its files to those it references: off only when
/// each of them is off, since not knowing it is the safe answer.
fn referenced_bind_option(root: &Path, config: &Path, packages: &[NodePackage]) -> Option<bool> {
    let referenced = referenced(root, config, packages);
    let every_off = !referenced.is_empty() && referenced.iter().all(|referenced| bind_option(referenced) == Some(false));
    (every_off && has_no_files(root, config, packages)).then_some(false)
}

/// Whether `config` has no files of its own: `files` or `include` is set and neither has an entry.
fn has_no_files(root: &Path, config: &Path, packages: &[NodePackage]) -> bool {
    let lists = ["files", "include"].map(|key| lists_files(root, config, key, packages, 0));
    lists.iter().any(Option::is_some) && !lists.contains(&Some(true))
}

/// Whether the list `key` of `config`, or else of the last config it extends that sets it, has an
/// entry. A base that cannot be found may have one.
fn lists_files(root: &Path, config: &Path, key: &str, packages: &[NodePackage], depth: usize) -> Option<bool> {
    let json = read(config);
    if let Some(list) = json.get(key) {
        return Some(list.as_array().is_none_or(|entries| !entries.is_empty()));
    }
    extended(&json, depth).into_iter().rev().find_map(|base| {
        let target = extends_target(root, directory_of(config), base, packages);
        target.map_or(Some(true), |base| lists_files(root, &base, key, packages, depth + 1))
    })
}

fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..slash])
}

/// One config with its inherited values: its own `baseUrl` and `paths` win over the base's.
fn load(root: &Path, config: &Path, packages: &[NodePackage], depth: usize) -> NodeTsConfig {
    let json = read(config);
    let inherited = inherited(root, config, &json, packages, depth);
    let empty = Map::new();
    let options = json.get("compilerOptions").and_then(Value::as_object).unwrap_or(&empty);
    let directory = directory_of(config);
    let base_url = options.get("baseUrl").and_then(Value::as_str).map(|value| relative(root, &directory.join(value))).or(inherited.base_url);
    let flag = |name: &str| options.get(name).and_then(Value::as_bool);
    let unchecked_index = flag("noUncheckedIndexedAccess").or(inherited.unchecked_index);
    let strict = flag("strict").or(inherited.strict);
    let strict_bind = flag("strictBindCallApply").or(inherited.strict_bind);
    let Some(declared) = options.get("paths").and_then(Value::as_object) else {
        return NodeTsConfig { base_url, unchecked_index, strict, strict_bind, ..inherited };
    };
    let paths_base = Some(base_url.clone().unwrap_or_else(|| relative(root, directory)));
    let paths = declared
        .iter()
        .filter_map(|(pattern, value)| Some((pattern.clone(), value.as_array()?.iter().filter_map(Value::as_str).map(str::to_owned).collect())))
        .collect();
    NodeTsConfig { directory: String::new(), base_url, paths_base, paths, unchecked_index, strict, strict_bind }
}

/// The `extends` values of a config, none past the depth the chain is followed to.
fn extended(json: &Map<String, Value>, depth: usize) -> Vec<&str> {
    match json.get("extends").filter(|_| depth < MAX_EXTENDS_DEPTH) {
        Some(Value::String(one)) => vec![one],
        Some(Value::Array(several)) => several.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn inherited(root: &Path, config: &Path, json: &Map<String, Value>, packages: &[NodePackage], depth: usize) -> NodeTsConfig {
    extended(json, depth).into_iter().map(|extended| base(root, config, extended, packages, depth)).fold(NodeTsConfig::default(), |earlier, later| {
        let base_url = later.base_url.clone().or_else(|| earlier.base_url.clone());
        let unchecked_index = later.unchecked_index.or(earlier.unchecked_index);
        let strict = later.strict.or(earlier.strict);
        let strict_bind = later.strict_bind.or(earlier.strict_bind);
        // the later config wins, and `paths` are never merged
        let kept = if later.paths_base.is_some() { later } else { earlier };
        NodeTsConfig { base_url, unchecked_index, strict, strict_bind, ..kept }
    })
}

/// The `compilerOptions` of `config` over those of the configs it extends, the later one winning.
/// The workspace packages are listed into `listed` only when an `extends` names one.
pub(super) fn compiler_options(root: &Path, config: &Path, listed: &OnceCell<Vec<NodePackage>>) -> Map<String, Value> {
    options_at(root, config, listed, 0)
}

fn options_at(root: &Path, config: &Path, listed: &OnceCell<Vec<NodePackage>>, depth: usize) -> Map<String, Value> {
    let json = read(config);
    let mut options = Map::new();
    for base in extended(&json, depth) {
        let known: &[NodePackage] = if is_path(base) { &[] } else { listed.get_or_init(|| packages(root)) };
        if let Some(base) = extends_target(root, directory_of(config), base, known) {
            options.extend(options_at(root, &base, listed, depth + 1));
        }
    }
    if let Some(Value::Object(own)) = json.get("compilerOptions") {
        options.extend(own.clone());
    }
    options
}

/// Whether an `extends` value is a path rather than the name of a package.
fn is_path(extended: &str) -> bool {
    extended.starts_with('.') || extended.starts_with('/')
}

/// The config an `extends` value names, with its own inherited values.
fn base(root: &Path, config: &Path, extended: &str, packages: &[NodePackage], depth: usize) -> NodeTsConfig {
    match extends_target(root, directory_of(config), extended, packages) {
        Some(base) => load(root, &base, packages, depth + 1),
        None => {
            log::warn!("event=tsconfig-extends outcome=unresolved config={}", relative(root, config));
            NodeTsConfig::default()
        }
    }
}

/// The file an `extends` value names: a path, else the config of a workspace package or of one
/// installed at the root.
fn extends_target(root: &Path, directory: &Path, extended: &str, packages: &[NodePackage]) -> Option<PathBuf> {
    if is_path(extended) {
        let path = normalize(&directory.join(extended));
        return existing(path.clone()).or_else(|| existing(PathBuf::from(format!("{}{JSON_EXTENSION}", path.display()))));
    }
    let segments = if extended.starts_with('@') { 2 } else { 1 };
    let parts: Vec<&str> = extended.splitn(segments + 1, '/').collect();
    if parts.len() < segments {
        return None;
    }
    let name = parts[..segments].join("/");
    let rest = parts.get(segments).copied().unwrap_or_default();
    let package = packages.iter().find(|package| package.name == name).map_or_else(|| root.join("node_modules").join(&name), |package| root.join(&package.directory));
    if rest.is_empty() {
        return existing(package.join(TSCONFIG));
    }
    existing(package.join(rest)).or_else(|| existing(package.join(format!("{rest}{JSON_EXTENSION}"))))
}

fn existing(path: PathBuf) -> Option<PathBuf> {
    path.is_file().then_some(path)
}

fn directory_of(file: &Path) -> &Path {
    file.parent().unwrap_or(file)
}

/// `path` relative to `root`, with `/` separators and `.` and `..` removed.
fn relative(root: &Path, path: &Path) -> String {
    let path = normalize(path);
    let root = normalize(root);
    let relative = path.strip_prefix(&root).map_or_else(|_| path.clone(), Path::to_path_buf);
    relative.to_string_lossy().replace('\\', "/")
}

fn normalize(path: &Path) -> PathBuf {
    let mut normal = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normal.pop();
            }
            other => normal.push(other),
        }
    }
    normal
}

/// A JSON object read leniently from a file that may hold comments and trailing commas; an absent
/// or malformed file is an empty object.
pub(super) fn read(file: &Path) -> Map<String, Value> {
    let Ok(text) = fs::read_to_string(file) else {
        return Map::new();
    };
    if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&plain(&text)) {
        return map;
    }
    log::warn!("event=node-manifest outcome=unreadable file={}", file.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned()));
    Map::new()
}

/// JSONC text as plain JSON: comments and trailing commas removed, strings kept.
fn plain(text: &str) -> String {
    without_trailing_commas(&without_comments(text))
}

fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '"' {
            rest = copy_string(rest, &mut out);
        } else if let Some(after) = rest.strip_prefix("//") {
            rest = after.find('\n').map_or("", |newline| &after[newline..]);
        } else if let Some(after) = rest.strip_prefix("/*") {
            rest = after.find("*/").map_or("", |end| &after[end + 2..]);
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

fn without_trailing_commas(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '"' {
            rest = copy_string(rest, &mut out);
            continue;
        }
        let after = &rest[c.len_utf8()..];
        let closes = after.trim_start().starts_with(['}', ']']);
        if c != ',' || !closes {
            out.push(c);
        }
        rest = after;
    }
    out
}

/// Copies the string that starts `text` into `out`, escapes included, and returns what follows it.
fn copy_string<'t>(text: &'t str, out: &mut String) -> &'t str {
    let mut chars = text.char_indices().skip(1);
    out.push('"');
    while let Some((at, c)) = chars.next() {
        out.push(c);
        if c == '\\' {
            if let Some((_, escaped)) = chars.next() {
                out.push(escaped);
            }
        } else if c == '"' {
            return &text[at + 1..];
        }
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{FileSummary, Reference, Span};

    fn write(root: &Path, path: &str, text: &str) {
        let file = root.join(path);
        fs::create_dir_all(file.parent().expect("parent")).expect("dirs");
        fs::write(file, text).expect("write");
    }

    #[test]
    fn jsonc_loses_comments_and_trailing_commas_but_not_strings() {
        assert_eq!(plain("{\"a\": \"//x,}\", // note\n /* b */ \"c\": [1,],}"), "{\"a\": \"//x,}\", \n  \"c\": [1]}");
    }

    #[test]
    fn workspace_packages_and_extended_paths_resolve_imports() {
        let dir = std::env::temp_dir().join(format!("ward-node-deps-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        let root = dir.as_path();
        write(root, "package.json", r#"{"name": "app", "workspaces": ["packages/*"]}"#);
        write(root, "packages/ui/package.json", r#"{"name": "@acme/ui", "exports": {".": {"import": "./src/index.ts"}}}"#);
        write(root, "tsconfig.base.json", "{ // shared\n \"compilerOptions\": {\"paths\": {\"@lib/*\": [\"src/lib/*\"],},},}");
        write(root, "tsconfig.json", r#"{"extends": "./tsconfig.base"}"#);
        let unit = |path: &str| SourceUnit::new(path, AnalysisLanguage::TypeScript, "").expect("unit");
        let units = [unit("src/main.ts"), unit("src/lib/util.ts"), unit("packages/ui/src/index.ts")];
        let supports = NodeDependencyAdapters::default().for_project(root, &units);
        assert_eq!(supports.len(), 2);
        let span = Span::from_byte_range("", 0..0).expect("span");
        let reference = |specifier: &str| Reference { specifier: specifier.to_owned(), span, deferred: false };
        let summary = FileSummary::declarations("src/main.ts", Vec::new(), vec![reference("static:@lib/util"), reference("static:@acme/ui"), reference("static:react")], Vec::new());
        let edges: Vec<String> = supports[0].resolver.resolve(&[summary]).into_iter().map(|edge| edge.to).collect();
        assert_eq!(edges, ["src/lib/util.ts", "packages/ui/src/index.ts"]);
        assert_eq!(supports[0].resolver.entry_files(), BTreeSet::from(["packages/ui/src/index.ts".to_owned()]));
        fs::remove_dir_all(&dir).expect("clean");
    }

    #[test]
    fn the_index_option_is_read_from_the_config_its_bases_and_its_references() {
        let dir = std::env::temp_dir().join(format!("ward-node-index-option-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        let on = r#"{"compilerOptions": {"noUncheckedIndexedAccess": true}}"#;
        write(&dir, "own/tsconfig.json", on);
        write(&dir, "node_modules/@acme/strictest/tsconfig.json", on);
        write(&dir, "plain.json", "{}");
        write(&dir, "installed/tsconfig.json", r#"{"extends": "@acme/strictest/tsconfig.json"}"#);
        write(&dir, "several/tsconfig.json", r#"{"extends": ["@acme/strictest", "../plain.json"]}"#);
        write(&dir, "off/tsconfig.json", r#"{"extends": "../own/tsconfig.json", "compilerOptions": {"noUncheckedIndexedAccess": false}}"#);
        write(&dir, "split/tsconfig.json", r#"{"files": [], "references": [{"path": "./tsconfig.node.json"}, {"path": "./tsconfig.app.json"}, {"path": "../own"}]}"#);
        write(&dir, "split/tsconfig.node.json", "{}");
        write(&dir, "split/tsconfig.app.json", r#"{"compilerOptions": {"noUncheckedIndexedAccess": false}}"#);
        write(&dir, "unset/tsconfig.json", "{}");
        let folders = ["own", "installed", "several", "off", "split", "unset", "none"];
        let layout = layout(&dir, folders.iter().map(|folder| format!("{folder}/a.ts")).collect());
        let read: Vec<bool> = folders.iter().map(|folder| ward_lang_node::domain::dependency::index_may_be_undefined(&layout, &format!("{folder}/a.ts"))).collect();
        fs::remove_dir_all(&dir).expect("clean");
        assert_eq!(read, [true, true, true, false, true, false, false]);
    }

    #[test]
    fn the_bind_option_is_read_from_the_config_its_bases_and_its_references() {
        let dir = std::env::temp_dir().join(format!("ward-node-bind-option-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", fs::remove_dir_all(&dir));
        let off = r#"{"compilerOptions": {"strictBindCallApply": false}}"#;
        let on = r#"{"compilerOptions": {"strictBindCallApply": true}}"#;
        write(&dir, "node_modules/@acme/loose/tsconfig.json", off);
        write(&dir, "off.json", off);
        write(&dir, "on.json", on);
        write(&dir, "strict.json", r#"{"compilerOptions": {"strict": true}}"#);
        write(&dir, "plain.json", "{}");
        write(&dir, "including.json", r#"{"include": ["src"]}"#);
        let configs = [
            ("off", off.to_owned(), Some(false)),
            ("on", on.to_owned(), Some(true)),
            ("strict", r#"{"compilerOptions": {"strict": true}}"#.to_owned(), Some(true)),
            ("loose", r#"{"compilerOptions": {"strict": false}}"#.to_owned(), Some(false)),
            ("off-under-strict", r#"{"compilerOptions": {"strict": true, "strictBindCallApply": false}}"#.to_owned(), Some(false)),
            ("on-without-strict", r#"{"compilerOptions": {"strict": false, "strictBindCallApply": true}}"#.to_owned(), Some(true)),
            ("strict-over-base", r#"{"extends": "../off.json", "compilerOptions": {"strict": true}}"#.to_owned(), Some(false)),
            ("strict-off-over-base", r#"{"extends": "../on.json", "compilerOptions": {"strict": false}}"#.to_owned(), Some(true)),
            ("path", r#"{"extends": "../off.json"}"#.to_owned(), Some(false)),
            ("installed", r#"{"extends": "@acme/loose/tsconfig.json"}"#.to_owned(), Some(false)),
            ("paths", r#"{"extends": "../off.json", "compilerOptions": {"paths": {}}}"#.to_owned(), Some(false)),
            ("later-wins", r#"{"extends": ["../off.json", "../on.json"]}"#.to_owned(), Some(true)),
            ("earlier-kept", r#"{"extends": ["../off.json", "../plain.json"]}"#.to_owned(), Some(false)),
            ("option-over-later-strict", r#"{"extends": ["../off.json", "../strict.json"]}"#.to_owned(), Some(false)),
            ("references-off", r#"{"files": [], "references": [{"path": "../off.json"}, {"path": "../loose"}]}"#.to_owned(), Some(false)),
            ("references-one-unset", r#"{"files": [], "references": [{"path": "../off.json"}, {"path": "../plain.json"}]}"#.to_owned(), None),
            ("references-one-on", r#"{"files": [], "references": [{"path": "../off.json"}, {"path": "../strict.json"}]}"#.to_owned(), None),
            ("references-none", r#"{"files": [], "references": []}"#.to_owned(), None),
            ("references-no-file-list", r#"{"references": [{"path": "../off.json"}]}"#.to_owned(), None),
            ("references-include-empty", r#"{"include": [], "references": [{"path": "../off.json"}]}"#.to_owned(), Some(false)),
            ("references-with-include", r#"{"files": [], "include": ["src"], "references": [{"path": "../off.json"}]}"#.to_owned(), None),
            ("references-with-files", r#"{"files": ["a.ts"], "references": [{"path": "../off.json"}]}"#.to_owned(), None),
            ("references-inherited-include", r#"{"extends": "../including.json", "files": [], "references": [{"path": "../off.json"}]}"#.to_owned(), None),
            ("references-emptied-include", r#"{"extends": "../including.json", "files": [], "include": [], "references": [{"path": "../off.json"}]}"#.to_owned(), Some(false)),
            ("references-base-not-found", r#"{"extends": "../absent.json", "files": [], "references": [{"path": "../off.json"}]}"#.to_owned(), None),
            ("own-over-references", r#"{"compilerOptions": {"strict": true}, "references": [{"path": "../off.json"}]}"#.to_owned(), Some(true)),
            ("unset", "{}".to_owned(), None),
        ];
        for (folder, text, _) in &configs {
            write(&dir, &format!("{folder}/tsconfig.json"), text);
        }
        let folders = configs.iter().map(|(folder, ..)| *folder).chain(["none"]);
        let layout = layout(&dir, folders.map(|folder| format!("{folder}/a.ts")).collect());
        let read: Vec<(&str, Option<bool>)> = configs.iter().map(|(folder, ..)| (*folder, layout.tsconfigs.iter().find(|config| config.directory == *folder).and_then(|config| config.strict_bind))).collect();
        let any: Vec<&str> = configs.iter().map(|(folder, ..)| *folder).chain(["none"]).filter(|folder| ward_lang_node::domain::dependency::bind_gives_any(&layout, &format!("{folder}/a.ts"))).collect();
        fs::remove_dir_all(&dir).expect("clean");
        let expected: Vec<(&str, Option<bool>)> = configs.iter().map(|(folder, _, value)| (*folder, *value)).collect();
        assert_eq!(read, expected);
        let off: Vec<&str> = configs.iter().filter(|(.., value)| *value == Some(false)).map(|(folder, ..)| *folder).collect();
        assert_eq!(any, off);
    }
}
