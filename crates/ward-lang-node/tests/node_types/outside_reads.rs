//! What the outside reads parse, keep and check again (#1399).

use super::scenarios::MemoryCache;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_analysis_api::domain::ir::{AnalysisLanguage, FileSummary, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::{DependencyResolver, FileSummarizer, LanguageFrontend, OutsideReads, ParseResult};
use ward_frontend_node::infrastructure::typescript::TypeScriptFrontend;
use ward_lang_node::application::outside::{ProjectResolution, ProjectSources};
use ward_lang_node::domain::dependency::{NodeProjectLayout, NodeResolver};
use ward_lang_node::domain::summary::KeyedNodeSummarizer;
use ward_lang_node::domain::types::files::DeclarationFiles;

struct Project {
    files: BTreeMap<String, String>,
    walked: BTreeSet<String>,
    layout: NodeProjectLayout,
}

impl Project {
    fn of(files: &[(&str, &str)]) -> Arc<Self> {
        let files: BTreeMap<String, String> = files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
        let walked: BTreeSet<String> = files.keys().cloned().collect();
        let layout = NodeProjectLayout { files: walked.clone(), ..NodeProjectLayout::default() };
        Arc::new(Self { files, walked, layout })
    }
}

impl DeclarationFiles for Project {
    fn read(&self, path: &str) -> Option<String> {
        self.files.get(path).cloned()
    }

    fn exists(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    fn list(&self, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn package_hash(&self, _: &str) -> Option<String> {
        None
    }
}

impl ProjectSources for Project {
    fn source_files(&self) -> &BTreeSet<String> {
        &self.walked
    }

    fn layout(&self) -> &NodeProjectLayout {
        &self.layout
    }

    fn files(&self) -> &dyn DeclarationFiles {
        self
    }
}

/// The TypeScript frontend, counting the files it parses.
#[derive(Default)]
struct Counting(AtomicUsize);

impl LanguageFrontend for Counting {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        self.0.fetch_add(1, Ordering::Relaxed);
        TypeScriptFrontend.parse(unit)
    }
}

const USE: &str = "import { a } from './barrel';\nimport './other';\n";
const OTHER: &str = "export const other = 1;\n";

/// The summaries of the units `src/use.ts` and `src/other.ts`.
fn summaries() -> Vec<FileSummary> {
    [("src/use.ts", USE), ("src/other.ts", OTHER)]
        .into_iter()
        .map(|(path, text)| {
            let unit = SourceUnit::new(path, AnalysisLanguage::TypeScript, text).expect("unit");
            let tree: SyntaxNode = TypeScriptFrontend.parse(&unit).tree;
            KeyedNodeSummarizer.summarize(&unit, &tree)
        })
        .collect()
}

/// The reads of the units over a project whose `lib.ts` holds `lib`, and the files parsed for them.
fn reads(lib: &str, kept: &Arc<MemoryCache>) -> (OutsideReads, usize, ProjectResolution) {
    let project = Project::of(&[("src/use.ts", USE), ("src/other.ts", OTHER), ("src/barrel.ts", "export * from '../lib';\n"), ("lib.ts", lib), ("unused.ts", "export {};\n")]);
    let paths = BTreeSet::from(["src/use.ts".to_owned(), "src/other.ts".to_owned()]);
    let layout = NodeProjectLayout { files: paths.clone(), ..NodeProjectLayout::default() };
    let parsed = Arc::new(Counting::default());
    let resolution = ProjectResolution::new(NodeResolver::new(layout), paths, project, parsed.clone(), kept.clone());
    let found = resolution.outside_reads(&summaries());
    (found, parsed.0.load(Ordering::Relaxed), resolution)
}

#[test]
fn only_a_file_that_is_no_unit_and_is_imported_is_parsed_and_only_when_it_changes() {
    let kept = Arc::new(MemoryCache::default());
    let lib = "export function a(): number { return 1; }\n";
    let (first, parsed, _) = reads(lib, &kept);
    assert_eq!(parsed, 2, "the barrel and what it names, no unit and no file that nothing imports");
    assert_eq!(first.files.keys().collect::<Vec<_>>(), ["src/use.ts"], "the other unit reaches units alone");
    assert_eq!(reads(lib, &kept).1, 0, "nothing changed");
    let (body, parsed, _) = reads("export function a(): number { return 2; }\n", &kept);
    assert_eq!((parsed, &body.files), (1, &first.files), "no declaration changed");
    assert_ne!(body.record, first.record, "a later run reads the file again");
    assert_ne!(reads("export function a(): string { return ''; }\n", &kept).0.files, first.files);
}

#[test]
fn a_file_that_does_not_parse_is_not_kept() {
    let kept = Arc::new(MemoryCache::default());
    let broken = "export function a(: number {\n";
    assert_eq!(reads(broken, &kept).1, 2);
    assert_eq!(reads(broken, &kept).1, 1, "the barrel is kept, the broken file is read again");
}

#[test]
fn a_record_holds_until_a_file_it_read_or_missed_or_the_walk_changes() {
    let kept = Arc::new(MemoryCache::default());
    let lib = "export * from './later';\n";
    let (found, _, resolution) = reads(lib, &kept);
    assert!(resolution.outside_unchanged(&found.record));
    let (_, _, changed) = reads("export {};\n", &kept);
    assert!(!changed.outside_unchanged(&found.record), "a file it read changed");
    assert!(!resolution.outside_unchanged("missing\0src/use.ts\0./barrel\n"), "a missing file appeared");
    assert!(!resolution.outside_unchanged("walked\0another\n"));
    assert!(!resolution.outside_unchanged("unknown\n"));
}

#[test]
fn the_reads_of_some_units_alone_are_those_among_all_units() {
    let kept = Arc::new(MemoryCache::default());
    let (all, _, resolution) = reads("export function a(): number { return 1; }\n", &kept);
    for unit in ["src/use.ts", "src/other.ts", "src/absent.ts"] {
        let alone = resolution.outside_reads_of(&summaries(), &BTreeSet::from([unit.to_owned()]));
        let among: BTreeMap<String, String> = all.files.iter().filter(|(path, _)| *path == unit).map(|(path, digest)| (path.clone(), digest.clone())).collect();
        assert_eq!(alone.files, among, "{unit}");
    }
}
