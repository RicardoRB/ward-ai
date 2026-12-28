//! A cache held in memory and a frontend that counts its parses, for the tests of what a language
//! keeps between runs (#1406).
use std::collections::BTreeMap;
use std::sync::Mutex;
use ward_analysis_api::domain::ir::SourceUnit;
use ward_analysis_api::domain::port::{AnalysisCache, LanguageFrontend, ParseResult};

#[derive(Default)]
pub struct MemoryCache(Mutex<BTreeMap<String, String>>);

impl MemoryCache {
    pub fn entries(&self) -> BTreeMap<String, String> {
        self.0.lock().expect("cache").clone()
    }
}

impl AnalysisCache for MemoryCache {
    fn read(&self, key: &str) -> Option<String> {
        self.0.lock().expect("cache").get(key).cloned()
    }

    fn write(&self, key: &str, value: &str) {
        self.0.lock().expect("cache").insert(key.to_owned(), value.to_owned());
    }
}

/// A frontend, counting the parses of each path.
#[derive(Default)]
pub struct Counting<F> {
    frontend: F,
    parses: Mutex<BTreeMap<String, usize>>,
}

impl<F> Counting<F> {
    pub fn parses(&self) -> BTreeMap<String, usize> {
        self.parses.lock().expect("parses").clone()
    }
}

impl<F: LanguageFrontend> LanguageFrontend for Counting<F> {
    fn parse(&self, unit: &SourceUnit) -> ParseResult {
        *self.parses.lock().expect("parses").entry(unit.path().to_owned()).or_default() += 1;
        self.frontend.parse(unit)
    }
}

pub fn once(paths: &[&str]) -> BTreeMap<String, usize> {
    paths.iter().map(|path| ((*path).to_owned(), 1)).collect()
}
