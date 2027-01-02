//! #1399: every file of the project that the type facts of a unit open is in the closure of the
//! unit, so its declarations are in the key of the unit, or is one that the project-wide digest
//! holds: a `.d.ts`, a file that one references, or an installed package.

use super::scenarios::{ES5, LIB, MemoryCache, MemoryFiles};
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, FileSummary, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend, ScopeAnalysis, TypeFacts};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::domain::dependency::{ExportEntry, NodeFileSummarizer, NodePackage, NodeProjectLayout, NodeResolver, resolve};
use ward_lang_node::application::outside::{ProjectResolution, ProjectSources};
use ward_lang_node::domain::scopes::NodeScopes;
use ward_lang_node::domain::types::files::DeclarationFiles;
use ward_lang_node::domain::types::{NativeNodeTypeFacts, Program, path_references};
use ward_lang_node::infrastructure::builtins::NodeBuiltins;

/// A project in memory that records each file its reader opens.
struct Recorded {
    files: MemoryFiles,
    opened: Mutex<BTreeSet<String>>,
}

impl DeclarationFiles for Recorded {
    fn read(&self, path: &str) -> Option<String> {
        self.opened.lock().unwrap_or_else(PoisonError::into_inner).insert(path.to_owned());
        self.files.read(path)
    }

    fn exists(&self, path: &str) -> bool {
        self.files.exists(path)
    }

    fn list(&self, directory: &str) -> Vec<String> {
        self.files.list(directory)
    }

    fn package_hash(&self, _: &str) -> Option<String> {
        None
    }
}

fn spans(node: &SyntaxNode, found: &mut Vec<Span>) {
    found.push(node.span);
    node.children.iter().for_each(|child| spans(child, found));
}

/// The workspace package `packages/w`, which `require` and `import` enter at different files.
fn layout(units: &[&SourceUnit]) -> NodeProjectLayout {
    let entry = |condition: &str, target: &str| ExportEntry { conditions: vec![condition.to_owned()], target: target.to_owned() };
    let package = NodePackage {
        name: "@shop/w".to_owned(),
        directory: "packages/w".to_owned(),
        exports: vec![(".".to_owned(), vec![entry("import", "./esm.ts"), entry("require", "./cjs.ts")])],
        ..NodePackage::default()
    };
    NodeProjectLayout {
        files: units.iter().map(|unit| unit.path().to_owned()).collect(),
        tsconfigs: Vec::new(),
        packages: vec![package],
    }
}

/// One form of reference each: a relative import, a namespace import, `import x = require()`, a
/// star re-export, a named re-export, a type-only import, an `import()` type, a workspace package
/// entered by `import` and by `require`, an installed package, a global, and a script that a
/// reference of a global `.d.ts` names.
const APP: &str = "import { a } from './a';\nimport * as ns from './ns';\nimport eq = require('./eq');\nimport { starred } from './barrel';\nimport { renamed } from './named';\nimport type { Shape } from './shape';\nimport { load } from '@shop/w';\nimport required = require('@shop/w');\nimport { dep } from 'dep';\n\ndeclare const lazy: import('./lazy').Lazy;\ndeclare const shape: Shape;\n\nexport const all = [a(), ns.n(), eq.e(), starred(), renamed(), shape.size, load(), required.load(), dep(), lazy.go(), ambient(), helped()];\n";

const FILES: [(&str, &str); 18] = [
    ("src/app.ts", APP),
    ("src/req.ts", "import required = require('@shop/w');\n\nexport const value = required.load();\n"),
    ("src/a.ts", "export function a(): number { return 1; }\n"),
    ("src/ns.ts", "export function n(): number { return 1; }\n"),
    ("src/eq.ts", "export function e(): number { return 1; }\n"),
    ("src/barrel.ts", "export * from './star';\n"),
    ("src/star.ts", "export function starred(): number { return 1; }\n"),
    ("src/named.ts", "export { original as renamed } from './original';\n"),
    ("src/original.ts", "export function original(): number { return 1; }\n"),
    ("src/shape.ts", "export interface Shape { size: number }\n"),
    ("src/lazy.ts", "export interface Lazy { go(): number }\n"),
    ("src/helper.ts", "declare function helped(): number;\n"),
    ("packages/w/esm.ts", "export function load(): number { return 1; }\n"),
    ("packages/w/cjs.ts", "export function load(): string { return ''; }\n"),
    ("types/globals.d.ts", "/// <reference path=\"../src/helper.ts\" />\ndeclare function ambient(): number;\n"),
    ("node_modules/dep/package.json", "{\"name\": \"dep\", \"types\": \"index.d.ts\"}"),
    ("node_modules/dep/index.d.ts", "export declare function dep(): number;\n"),
    ("package.json", "{\"name\": \"shop\"}"),
];

/// The units of [`FILES`]: its source files outside `node_modules`.
fn units() -> Vec<SourceUnit> {
    FILES
        .iter()
        .filter(|(path, _)| path.ends_with(".ts") && !path.starts_with("node_modules/"))
        .map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::TypeScript, *text).expect("unit"))
        .collect()
}

/// The files that `from` depends on, directly or through others, as the key of its unit holds them.
fn closure(from: &str, units: &[SourceUnit]) -> BTreeSet<String> {
    let summaries: Vec<FileSummary> = units.iter().map(|unit| NodeFileSummarizer.summarize(unit, &TypeScriptFrontend.parse(unit).tree)).collect();
    let edges = NodeResolver::new(layout(&units.iter().collect::<Vec<_>>())).flow_edges(&summaries);
    let mut found = BTreeSet::new();
    let mut pending = vec![from.to_owned()];
    while let Some(file) = pending.pop() {
        for edge in edges.iter().filter(|edge| edge.from == file) {
            if found.insert(edge.to.clone()) {
                pending.push(edge.to.clone());
            }
        }
    }
    found
}

/// Every fact of every node of the unit at `path`, and the files that answering them opened.
fn opened_by(path: &str, units: &[SourceUnit]) -> BTreeSet<String> {
    let files = FILES.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).chain([(format!("{LIB}lib.esnext.full.d.ts"), ES5.to_owned())]);
    let recorded = Arc::new(Recorded { files: MemoryFiles::of(files.collect()), opened: Mutex::default() });
    let layout = layout(&units.iter().collect::<Vec<_>>());
    let project_files = layout.files.clone();
    let frontend: Arc<dyn LanguageFrontend> = Arc::new(TypeScriptFrontend);
    let resolver = Box::new(move |from: &str, specifier: &str| resolve(&layout, from, "static", specifier));
    let program = Program::new(recorded.clone(), Arc::new(MemoryCache::default()), frontend.clone(), &project_files, resolver);
    let scopes: Arc<dyn ScopeAnalysis> = Arc::new(NodeScopes::new(Arc::new(NodeBuiltins::typescript())));
    let unit = units.iter().find(|unit| unit.path() == path).expect("unit");
    let mut all = Vec::new();
    spans(&TypeScriptFrontend.parse(unit).tree, &mut all);
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Shape, FactKind::Call, FactKind::Members, FactKind::Constant, FactKind::Resolution]);
    let _ = NativeNodeTypeFacts::new(program, frontend, scopes).facts_of(unit, &all, &kinds);
    let opened = recorded.opened.lock().unwrap_or_else(PoisonError::into_inner);
    opened.clone()
}

/// The files that the facts of the unit at `path` open and that neither its closure nor the
/// project-wide digest holds.
fn unkeyed(path: &str, opened: &BTreeSet<String>) -> (Vec<String>, BTreeSet<String>) {
    let held = closure(path, &units());
    let referenced: BTreeSet<String> = FILES.iter().filter(|(file, _)| file.ends_with(".d.ts")).flat_map(|(file, text)| path_references(file, text)).collect();
    let project_wide = |file: &str| file.starts_with("node_modules/") || file.ends_with(".d.ts") || file.ends_with("package.json") || referenced.contains(file);
    (opened.iter().filter(|file| !project_wide(file) && !held.contains(*file) && *file != path).cloned().collect(), held)
}

#[test]
fn every_project_file_the_facts_of_a_unit_open_is_in_its_closure_or_in_the_project_digest() {
    let opened = opened_by("src/app.ts", &units());
    for wanted in ["src/a.ts", "src/star.ts", "src/original.ts", "src/shape.ts", "packages/w/esm.ts", "src/helper.ts"] {
        assert!(opened.contains(wanted), "the queries reach {wanted}: {opened:?}");
    }
    let (outside, held) = unkeyed("src/app.ts", &opened);
    assert!(outside.is_empty(), "opened outside the key: {outside:?}; closure {held:?}");
}

/// The facts read a `require` of a workspace package through its `import` entry, so the key holds
/// that file beside the one that `require` names.
#[test]
fn the_entry_that_the_facts_read_for_a_required_package_is_in_the_closure() {
    let opened = opened_by("src/req.ts", &units());
    assert!(opened.contains("packages/w/esm.ts"), "{opened:?}");
    let (outside, held) = unkeyed("src/req.ts", &opened);
    assert!(outside.is_empty(), "opened outside the key: {outside:?}; closure {held:?}");
}

/// The project of [`FILES`] as the dependency analysis sees it.
struct Sources {
    files: MemoryFiles,
    walked: BTreeSet<String>,
    layout: NodeProjectLayout,
}

impl ProjectSources for Sources {
    fn source_files(&self) -> &BTreeSet<String> {
        &self.walked
    }

    fn layout(&self) -> &NodeProjectLayout {
        &self.layout
    }

    fn files(&self) -> &dyn DeclarationFiles {
        &self.files
    }
}

/// With the unit alone, every other file it opens is one the run does not analyse, and the outside
/// reads hold each.
#[test]
fn every_file_that_is_no_unit_and_the_facts_open_is_in_the_outside_reads_of_the_unit() {
    let all = units();
    let app = all.iter().find(|unit| unit.path() == "src/app.ts").expect("unit");
    let paths = BTreeSet::from([app.path().to_owned()]);
    let full = layout(&all.iter().collect::<Vec<_>>());
    let sources = Sources {
        files: MemoryFiles::of(FILES.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect()),
        walked: full.files.clone(),
        layout: full,
    };
    let resolution = ProjectResolution::new(NodeResolver::new(layout(&[app])), paths, Arc::new(sources), Arc::new(TypeScriptFrontend), Arc::new(MemoryCache::default()));
    let summaries = [NodeFileSummarizer.summarize(app, &TypeScriptFrontend.parse(app).tree)];
    let reads = resolution.outside_reads(&summaries);
    assert!(reads.files.contains_key("src/app.ts"));
    let missed: Vec<String> = opened_by("src/app.ts", &all)
        .into_iter()
        .filter(|file| !file.starts_with("node_modules/") && !file.ends_with(".d.ts") && !file.ends_with("package.json") && file != "src/app.ts" && file != "src/helper.ts")
        .filter(|file| !reads.record.contains(&format!("file\0{file}\0")))
        .collect();
    assert!(missed.is_empty(), "opened outside the key: {missed:?}");
}
