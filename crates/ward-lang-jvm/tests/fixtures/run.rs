//! The run of every implemented rule on its fixtures: the positions of each `violating` and
//! `passing` file against `expected.txt`, with the type facts a fixture gets.

use crate::fixtures::{Engine, Language, engine, repository, rules};
use crate::rule_fixtures::{fixtures_dir, position};
use crate::rule_fixtures_case::CaseRunner;
use crate::rule_fixtures_name::unit_name;
use crate::rule_fixtures_sweep::{Sweep, assert_no_failures, sweep};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisFinding, Certainty, SourceUnit};
use ward_analysis_api::domain::port::TypeFacts;
use ward_analysis_engine::application::rule::{CheckRegistry, FixtureTypeFacts, FrontendSupport};
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};

/// Gives the native type facts of one unit.
pub type NativeFacts = fn(&SourceUnit) -> Arc<dyn TypeFacts>;

/// How a language's fixtures are read and judged by the run.
pub struct Reading {
    /// The native type facts of a unit alone, for the run that replaces each `types.json` by them.
    pub native: Option<NativeFacts>,
    /// The checks registered by a shared provider that this language does not run yet.
    pub unported: &'static [&'static str],
    /// Whether a unit also runs its project view and its duplicate-code view.
    pub whole_unit_views: bool,
    /// Whether a `low` finding is left out of the positions of the rules that read types only,
    /// not of every rule.
    pub low_of_types_only: bool,
    /// Whether a fixture with no `types.json` gets the native facts too.
    pub native_by_default: bool,
}

/// A run of the fixtures: the engine and how the language reads its fixtures.
struct Run<'a> {
    language: &'a Language,
    engine: Engine,
    reading: &'a Reading,
    /// The checks the providers register that the language runs.
    known: Vec<String>,
    /// Whether the native facts replace the `types.json` beside a fixture.
    forced: bool,
    /// Whether only the rules with a `types.json` run, from the native facts.
    native_only: bool,
}

impl Run<'_> {
    /// The native facts the run gives a unit, when it uses them.
    fn native(&self) -> Option<NativeFacts> {
        self.reading.native.filter(|_| self.forced || self.reading.native_by_default)
    }
}

/// The frontend, with the facts a fixture gets: the `types.json` beside it, or the native facts of
/// the unit in their place when the run forces them (or, with no `types.json`, when the language
/// gives its fixtures native facts by default).
fn supports_for(run: &Run<'_>, file: &Path, unit: &SourceUnit) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    let has_json = types.is_file();
    let facts: Arc<dyn TypeFacts> = match run.native() {
        Some(native) if run.forced || (!has_json && run.reading.native_by_default) => native(unit),
        _ if has_json => {
            let json = fs::read_to_string(&types).expect("types.json");
            Arc::new(FixtureTypeFacts::parse(&json).unwrap_or_else(|e| panic!("{}: {e}", types.display())))
        }
        _ => return run.engine.supports.clone(),
    };
    run.engine
        .supports
        .iter()
        .map(|support| support.clone().with_type_facts(Arc::clone(&facts)))
        .collect()
}

impl CaseRunner for Run<'_> {
    fn extensions(&self) -> &[&str] {
        std::slice::from_ref(&self.engine.extension)
    }

    fn positions(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String> {
        let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let unit = SourceUnit::new(unit_name(file), self.engine.language, &text).expect("unit");
        let supports = supports_for(self, file, &unit);
        let result = self
            .engine
            .rules
            .run(std::slice::from_ref(&unit), &supports, std::slice::from_ref(rule));
        if !result.execution_errors().is_empty() || !result.not_run().is_empty() {
            return Err("not run".to_owned());
        }
        let extra = whole_unit_findings(self, rule, std::slice::from_ref(&unit), &supports);
        Ok(result
            .findings()
            .iter()
            .chain(extra.iter())
            .filter(|f| f.rule_id() == rule.id())
            // a `low` finding of a rule that reads types is checked by the unknown-type contract, not here (#1030);
            // a rule that declares `certainty = "low"` itself reports it here
            .filter(|f| {
                (self.reading.low_of_types_only && rule.capability() != RuleCapability::Types)
                    || f.certainty() == Certainty::High
            })
            .map(position)
            .collect())
    }
}

impl Sweep for Run<'_> {
    fn rules(&self) -> Vec<RuleDefinition> {
        rules(self.language)
    }

    fn directory_of(&self, rule: &RuleDefinition) -> PathBuf {
        fixtures_dir(&repository(), rule)
    }

    fn known(&self) -> &[String] {
        &self.known
    }

    fn takes(&self, directory: &Path) -> bool {
        !self.native_only || directory.join("types.json").is_file()
    }

    fn runs_other_matchers(&self) -> bool {
        false
    }
}

/// The findings of the project view and the duplicate-code view of the units, for a language that
/// runs them.
fn whole_unit_findings(
    run: &Run<'_>,
    rule: &RuleDefinition,
    units: &[SourceUnit],
    supports: &[FrontendSupport],
) -> Vec<AnalysisFinding> {
    if !run.reading.whole_unit_views {
        return Vec::new();
    }
    let rules = std::slice::from_ref(rule);
    let mut found = run.engine.rules.run_project(units, supports, rules);
    found.extend(run.engine.rules.run_duplicates(units, supports, rules));
    found
}

/// Runs every implemented rule of `language` on its fixtures and fails on any rule that differs.
pub fn run(language: &Language, reading: &Reading) {
    assert_no_failures(&run_with(language, reading, false));
}

/// Runs every implemented rule of `language` and returns what differed, sorted; `native` runs only the
/// rules with a `types.json`, from the native facts in its place.
pub fn run_with(language: &Language, reading: &Reading, native: bool) -> Vec<String> {
    let registry = CheckRegistry::new((language.providers)()).expect("registry");
    let known = registry
        .names()
        .iter()
        .filter(|name| !reading.unported.contains(*name))
        .map(|n| (*n).to_owned())
        .collect();
    assert!(!native || reading.native.is_some(), "native facts for the native run");
    // `WARD_NATIVE_FACTS=1` uses the native facts even beside a `types.json`, to compare the two.
    let forced = native || std::env::var("WARD_NATIVE_FACTS").is_ok_and(|v| v == "1");
    let run = Run { language, engine: engine(language, registry), reading, known, forced, native_only: native };
    let mut failures = sweep(&run);
    failures.sort();
    failures
}
