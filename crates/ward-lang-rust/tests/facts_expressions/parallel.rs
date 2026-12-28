//! The crates of a project are prepared on the permits that are free, each after the crates it
//! depends on, and the facts do not depend on how many there are (#1406).
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, PoisonError};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ProjectContext, TypeFacts, WorkLimit};
use ward_analysis_api::domain::types::FactKind;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_rust::infrastructure::facts::CompilerFacts;

fn package(name: &str, dependencies: &[&str]) -> (String, String) {
    let dependencies: String = dependencies.iter().map(|other| format!("{other} = {{ path = \"../{other}\" }}\n")).collect();
    (format!("crates/{name}/Cargo.toml"), format!("[package]\nname = \"{name}\"\nedition = \"2021\"\n[dependencies]\n{dependencies}"))
}

/// `aa` is under `bb` and `cc`, which `dd` joins again, `ee` follows `dd` in a chain, `ff` takes a
/// file of `aa` in, and `gg` stands alone.
fn workspace() -> (Vec<SourceUnit>, BTreeMap<String, String>) {
    let mut manifests: BTreeMap<String, String> = [package("aa", &[]), package("bb", &["aa"]), package("cc", &["aa"]), package("dd", &["bb", "cc"]), package("ee", &["dd"]), package("ff", &[]), package("gg", &[])].into();
    manifests.insert("Cargo.toml".to_owned(), "[workspace]\nmembers = [\"crates/*\"]\n".to_owned());
    let files = [
        ("aa", "lib", "pub struct Held(pub Vec<u8>);\npub trait Size { fn size(&self) -> usize; }\nimpl Size for Held { fn size(&self) -> usize { self.0.len() } }\n"),
        ("aa", "shared", "pub fn shared(v: Vec<u8>) -> usize { v.len() }\n"),
        ("bb", "lib", "pub fn bb(h: aa::Held) -> usize { use aa::Size; let n = h.size(); n }\n"),
        ("cc", "lib", "pub fn cc(h: aa::Held) -> usize { let v = h.0; v.len() }\n"),
        ("dd", "lib", "pub fn dd(h: aa::Held, i: aa::Held) -> usize { bb::bb(h) + cc::cc(i) }\n"),
        ("ee", "lib", "pub fn ee(h: aa::Held, i: aa::Held) -> usize { let n = dd::dd(h, i); n.count_ones() as usize }\n"),
        ("ff", "lib", "#[path = \"../../aa/src/shared.rs\"]\nmod shared;\nfn f() -> usize { shared::shared(Vec::new()) }\n"),
        ("gg", "lib", "fn read(s: String) -> usize { s.len() }\nfn g() -> usize { read(String::new()) }\n"),
    ];
    let units = files.iter().map(|(name, file, text)| SourceUnit::new(format!("crates/{name}/src/{file}.rs"), AnalysisLanguage::Rust, *text).expect("unit")).collect();
    (units, manifests)
}

fn spans(node: &SyntaxNode, found: &mut Vec<Span>) {
    found.push(node.span);
    node.children.iter().for_each(|child| spans(child, found));
}

/// Every fact of every place of the unit, of both parts.
fn facts_of(facts: &dyn TypeFacts, unit: &SourceUnit) -> String {
    let mut places = Vec::new();
    spans(&RustFrontend.parse(unit).tree, &mut places);
    let kinds = BTreeSet::from([FactKind::Type, FactKind::Call, FactKind::Members, FactKind::Constant, FactKind::Resolution]);
    let known = facts.facts_of(unit, &places, &kinds);
    places.iter().map(|span| format!("{:?}\n", known.at(span))).collect()
}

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

/// The facts of every file, asked by the workers of a limit of `threads` permits, as the rules ask;
/// with `missed`, after a load for the crates of that file alone, as after an edit.
fn every_fact(threads: usize, missed: Option<usize>) -> Vec<String> {
    let (units, manifests) = workspace();
    let limit = Arc::new(WorkLimit::new(threads).expect("limit"));
    let context = ProjectContext::new(units.clone(), manifests, Arc::new(RustFrontend), Arc::clone(&limit)).with_cache(Arc::new(Kept::default()));
    let facts = CompilerFacts::new().for_project(&context).expect("facts of the project");
    if let Some(edited) = missed {
        facts.prefetch_missed(&[&units[edited]]);
    }
    limit.map(&units, |unit| facts_of(facts.as_ref(), unit))
}

#[test]
fn the_facts_of_a_workspace_are_the_same_with_one_two_and_four_threads() {
    let serial = every_fact(1, None);
    assert!(serial.iter().any(|facts| facts.contains("count_ones")), "the facts are not empty");
    for threads in [2, 4] {
        assert_eq!(every_fact(threads, None), serial, "{threads} threads");
    }
}

/// The fifth file is the root of `dd`, which the other crates of the chain and the diamond are under
/// or over.
#[test]
fn the_facts_are_the_same_when_only_the_crates_of_an_edited_file_are_prepared_first() {
    let serial = every_fact(1, None);
    for threads in [1, 2, 4] {
        assert_eq!(every_fact(threads, Some(4)), serial, "{threads} threads");
    }
}
