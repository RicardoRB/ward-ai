//! What a question about a source file makes the analyzer work out (#1359): no crate of tests,
//! benches or examples. The crates are read from the span the analyzer opens for each name table it
//! works out. That listening is per thread and tracing caches per call site what nobody listens to,
//! so this test has a binary of its own, where no other test runs beside it.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span};
use ward_analysis_api::domain::port::{AnalysisCache, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

#[derive(Default)]
struct Kept(Mutex<BTreeMap<String, String>>);

impl AnalysisCache for Kept {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(key.to_owned(), value.to_owned());
    }
}

/// The names of the crates whose name tables the analyzer worked out while this listened.
#[derive(Clone, Default)]
struct DefMaps(Arc<Mutex<BTreeSet<String>>>);

impl tracing::field::Visit for DefMaps {
    fn record_debug(&mut self, _: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(format!("{value:?}").trim_matches('"').to_owned());
    }
}

impl tracing::Subscriber for DefMaps {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.name() == "crate_def_map_query"
    }

    fn new_span(&self, attributes: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        attributes.record(&mut self.clone());
        tracing::span::Id::from_u64(1)
    }

    fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, _: &tracing::Event<'_>) {}
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

/// A library with a private function and a short associated function of a public type that it takes
/// as a value, and a test, a bench and an example that spell their names.
fn targeted() -> Vec<SourceUnit> {
    let lib = "pub struct Held;\npub(crate) struct Owned { pub a: u32 }\nimpl Held {\n    pub(crate) fn mk(o: Owned) -> u32 { o.a }\n    pub fn get(&self) -> u32 { Self::mk(Owned { a: 1 }) }\n}\nmod other;\n\
        fn read(o: Owned) -> u32 { o.a }\npub(crate) fn shared(o: Owned) -> u32 { read(o) }\n";
    let user = "use app::Held;\n#[test]\nfn t() {\n    let read = 1;\n    let shared = read;\n    let mk = Held.get() + shared;\n    assert_eq!(mk, 2);\n    assert_eq!(Held.get(), Held::mk(2));\n}\nfn main() {}\n";
    let unit = |path: &str, text: &str| SourceUnit::new(path, AnalysisLanguage::Rust, text).expect("unit");
    let other = "pub fn take() { let f = crate::Held::mk; }\n";
    vec![unit("src/lib.rs", lib), unit("src/other.rs", other), unit("tests/it.rs", user), unit("benches/speed.rs", user), unit("examples/show.rs", user)]
}

/// Both parts of the facts of `unit`, at each word of it.
fn every_fact(facts: &dyn TypeFacts, unit: &SourceUnit) -> Arc<UnitTypeFacts> {
    let text = unit.text();
    let words = text.match_indices(|c: char| c.is_alphabetic()).filter_map(|(start, _)| {
        let end = text[start..].find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'))? + start;
        Span::from_byte_range(text, start..end).ok()
    });
    let spans: Vec<Span> = words.collect();
    facts.facts_of(unit, &spans, &BTreeSet::from([FactKind::Type, FactKind::Call, FactKind::Members, FactKind::Resolution]))
}

/// The crates worked out, and the facts given, when a run that analyses `asked` of the files of
/// [`targeted`] asks for each of them in turn.
fn worked_out(asked: &[&str]) -> (BTreeSet<String>, Vec<Arc<UnitTypeFacts>>) {
    let units = targeted();
    let manifests = BTreeMap::from([("Cargo.toml".to_owned(), "[package]\nname = \"app\"\nedition = \"2021\"\n".to_owned())]);
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), Arc::new(WorkLimit::serial())).with_cache(Arc::new(Kept::default()));
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    let targets: Vec<&SourceUnit> = asked.iter().filter_map(|path| units.iter().find(|unit| unit.path() == *path)).collect();
    let crates = DefMaps::default();
    let answers = tracing::subscriber::with_default(crates.clone(), || {
        facts.load_ahead(&targets);
        targets.iter().map(|unit| every_fact(facts.as_ref(), unit)).collect()
    });
    let found = crates.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
    (found, answers)
}

#[test]
fn a_question_about_a_source_file_works_out_no_crate_of_tests_benches_or_examples() {
    let (crates, alone) = worked_out(&["src/lib.rs"]);
    // Without `rust-src` there are no facts and nothing to work out.
    if alone.iter().all(|facts| facts.is_empty()) {
        return;
    }
    assert!(crates.contains("app"), "{crates:?}");
    for apart in ["it", "speed", "show"] {
        assert!(!crates.contains(apart), "{apart}: {crates:?}");
    }
    let (crates, after) = worked_out(&["tests/it.rs", "src/lib.rs"]);
    assert!(crates.contains("it") && !crates.contains("speed") && !crates.contains("show"), "{crates:?}");
    assert_eq!(alone.first(), after.last(), "the facts of a source file whether a test was asked first or not");
}
