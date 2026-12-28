//! Helpers of the tests that read the facts rust-analyzer gives for a small project: the facts of
//! every node of Ward's tree whose text, with no spaces, is the one asked for.
use crate::fact_project::project;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, SpanFacts, UnitTypeFacts};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::domain::trees::text;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

fn nodes<'a>(node: &'a SyntaxNode, found: &mut Vec<(&'a SyntaxNode, String)>) {
    found.push((node, text(node)));
    node.children.iter().for_each(|child| nodes(child, found));
}

/// A project analysed once: its facts are asked as many times as a test needs.
pub struct Probe {
    places: Vec<(Span, String)>,
    known: Arc<UnitTypeFacts>,
}

impl Probe {
    /// The project of one file, `src/lib.rs`.
    pub fn new(source: &str) -> Probe {
        Probe::of(&[("src/lib.rs", source)], "src/lib.rs")
    }

    /// The project of `files`, read through the file `at`.
    pub fn of(files: &[(&str, &str)], at: &str) -> Probe {
        let (units, facts) = project(files);
        Probe::read(&units, facts.as_ref(), at)
    }

    /// The project of the packages of `manifests` (path, text) with `files`, read through the file
    /// `at`. A path dependency must sort before the package that depends on it.
    pub fn in_packages(manifests: &[(&str, &str)], files: &[(&str, &str)], at: &str) -> Probe {
        let units: Vec<SourceUnit> = files.iter().map(|(path, source)| SourceUnit::new(*path, AnalysisLanguage::Rust, *source).expect("unit")).collect();
        let manifests: BTreeMap<String, String> = manifests.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
        let context = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial()));
        let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
        Probe::read(&units, facts.as_ref(), at)
    }

    fn read(units: &[SourceUnit], facts: &dyn TypeFacts, at: &str) -> Probe {
        let unit = units.iter().find(|unit| unit.path() == at).expect("file");
        let tree = RustFrontend.parse(unit).tree;
        let mut all = Vec::new();
        nodes(&tree, &mut all);
        let places: Vec<(Span, String)> = all.iter().map(|(node, spelled)| (node.span, spelled.clone())).collect();
        let spans: Vec<Span> = places.iter().map(|(span, _)| *span).collect();
        let kinds = BTreeSet::from([FactKind::Type, FactKind::Call, FactKind::Members, FactKind::Resolution]);
        Probe { places, known: facts.facts_of(unit, &spans, &kinds) }
    }

    /// The facts of each place whose text, with no spaces, is `wanted`, once for each place.
    pub fn facts(&self, wanted: &str) -> Vec<SpanFacts> {
        let mut seen: BTreeSet<Span> = BTreeSet::new();
        let found = self.places.iter().filter(|(_, spelled)| spelled == wanted).map(|(span, _)| *span).filter(|span| seen.insert(*span));
        found.map(|span| self.known.at(&span).clone()).collect()
    }

    pub fn notes(&self, wanted: &str) -> Vec<String> {
        self.facts(wanted).into_iter().flat_map(|found| found.annotations).collect()
    }

    pub fn has(&self, wanted: &str, note: &str) -> bool {
        self.notes(wanted).iter().any(|found| found == note)
    }

    /// The notes of the call target of each place whose text is `wanted`.
    pub fn call_notes(&self, wanted: &str) -> Vec<String> {
        self.facts(wanted).into_iter().filter_map(|found| found.call).flat_map(|call| call.annotations).collect()
    }

    /// The notes of each place whose text is `wanted` that start with `prefix`.
    pub fn notes_with(&self, wanted: &str, prefix: &str) -> Vec<String> {
        self.notes(wanted).into_iter().filter(|note| note.starts_with(prefix)).collect()
    }
}
