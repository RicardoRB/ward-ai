//! Every implemented Swift rule runs on its `violating` and `passing` fixtures (the files under
//! `testdata/rules/swift/<rule>/`) and reports exactly the positions of
//! `expected.txt`. A rule whose check is not registered yet is counted as pending, not failed; the
//! summary names the families, so a check that lands moves its rules from pending to passing.
//! `WARD_FIXTURES_CHECK=a,b` limits the run to the rules of those checks.

mod common;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures.rs"]
mod rule_fixtures;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_case.rs"]
mod rule_fixtures_case;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_name.rs"]
mod rule_fixtures_name;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_sweep.rs"]
mod rule_fixtures_sweep;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_unknown.rs"]
mod rule_fixtures_unknown;
#[path = "../../ward-analysis-engine/tests/support/rule_fixtures_views.rs"]
mod rule_fixtures_views;

use common::{engine, repository, rules};
use rule_fixtures::{expected, fixtures_dir, position};
use rule_fixtures_case::CaseRunner;
use rule_fixtures_name::unit_name;
use rule_fixtures_sweep::{Sweep, assert_no_failures, check_of, sweep};
use rule_fixtures_unknown::{UnknownTypes, reported_on, run_unknown_type, types_rules, unknown_type_case};
use rule_fixtures_views::all_findings;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, Certainty, DependencyEdge, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, DependencySupport};
use ward_analysis_engine::application::rule::{CheckRegistry, FixtureTypeFacts, FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::infrastructure::fragment::parse_fragment;
use ward_lang_swift::domain::summary::SwiftFileSummarizer;

/// The frontend, with the facts of the `types.json` beside the fixture, or with no facts when
/// there is none, as the Java catalog test gives every case (`FixtureTypeFacts.of`).
fn supports_for(engine: &(RuleEngine, Vec<FrontendSupport>), file: &Path) -> Vec<FrontendSupport> {
    let types = file.with_file_name("types.json");
    let json = if types.is_file() { fs::read_to_string(&types).expect("types.json") } else { "{}".to_owned() };
    let facts = FixtureTypeFacts::parse(&json)
        .unwrap_or_else(|e| panic!("{}: {e}", types.display()));
    engine
        .1
        .iter()
        .map(|support| support.clone().with_type_facts(Arc::new(facts.clone())))
        .collect()
}

/// No Swift rule reads import edges, so the fixtures need none.
struct NoEdges;

impl DependencyResolver for NoEdges {
    fn resolve(&self, _summaries: &[FileSummary]) -> Vec<DependencyEdge> {
        Vec::new()
    }
}

fn dependencies() -> Vec<DependencySupport> {
    vec![DependencySupport {
        language: AnalysisLanguage::Swift,
        summarizer: Arc::new(SwiftFileSummarizer),
        resolver: Arc::new(NoEdges),
    }]
}

/// The other files of the project a case is built in: the `.swift` files of `support/` beside the
/// fixture. Findings of those files are not compared.
fn support_units(file: &Path) -> Vec<SourceUnit> {
    let Ok(entries) = fs::read_dir(file.with_file_name("support")) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|e| e == "swift")).collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let text = fs::read_to_string(path).expect("support file");
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            SourceUnit::new(format!("support/{name}"), AnalysisLanguage::Swift, &text).expect("unit")
        })
        .collect()
}

/// The engine over the Swift rules and the checks the registry runs.
struct Swift {
    engine: (RuleEngine, Vec<FrontendSupport>),
    known: Vec<String>,
}

impl Swift {
    /// The `line:column` of each finding of the rule with `certainty`.
    fn positions_of(&self, rule: &RuleDefinition, file: &Path, certainty: Certainty) -> Result<Vec<String>, String> {
        let text = fs::read_to_string(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let unit = SourceUnit::new(unit_name(file), AnalysisLanguage::Swift, &text).expect("unit");
        let supports = supports_for(&self.engine, file);
        let mut units = vec![unit];
        units.extend(support_units(file));
        let name = unit_name(file);
        let found = all_findings(&self.engine.0, &units, &supports, rule, &dependencies())?;
        Ok(found
            .iter()
            .filter(|f| f.rule_id() == rule.id() && f.file().is_none_or(|path| path == name))
            // a `low` finding is checked by `expected-low.txt`, or by the unknown-type contract (#1030)
            .filter(|f| f.certainty() == certainty)
            .map(position)
            .collect())
    }
}

impl CaseRunner for Swift {
    fn extensions(&self) -> &[&str] {
        &["swift"]
    }

    fn positions(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String> {
        self.positions_of(rule, file, Certainty::High)
    }

    fn further_difference(&self, rule: &RuleDefinition, directory: &Path, suffix: &str, violating: &Path) -> Option<String> {
        if !directory.join(format!("expected-low{suffix}.txt")).is_file() {
            return None;
        }
        let low = self.positions_of(rule, violating, Certainty::Low);
        (low != Ok(expected(directory, &format!("-low{suffix}")))).then(|| format!("violating{suffix} (low): {low:?}"))
    }
}

impl Sweep for Swift {
    fn rules(&self) -> Vec<RuleDefinition> {
        rules()
    }

    fn directory_of(&self, rule: &RuleDefinition) -> PathBuf {
        fixtures_dir(&repository(), rule)
    }

    fn known(&self) -> &[String] {
        &self.known
    }

    fn runs_other_matchers(&self) -> bool {
        false
    }
}

impl UnknownTypes for Swift {
    fn found(&self, rule: &RuleDefinition, directory: &Path) -> Vec<String> {
        let (file, suffix) = unknown_type_case(directory, self.cases(directory), |stem| self.fixture(directory, stem));
        let text = fs::read_to_string(&file).expect("fixture");
        let unit = SourceUnit::new(unit_name(&file), AnalysisLanguage::Swift, &text).expect("unit");
        reported_on(&self.engine.0, &self.engine.1, unit, rule, directory, &suffix)
    }
}

/// The engine over the Swift rules, as `swift_providers` registers them. Swift rules name their
/// own unused-definition check and have no cyclic-import rule.
fn swift() -> Swift {
    let registry = CheckRegistry::new(swift_providers(parse_fragment)).expect("registry");
    let known = registry
        .names()
        .iter()
        .filter(|name| !matches!(**name, "unused-definition" | "cyclic-import"))
        .map(|name| (*name).to_owned())
        .collect();
    Swift { engine: engine(registry), known }
}

#[test]
fn every_implemented_swift_rule_matches_its_fixtures() {
    assert_no_failures(&sweep(&swift()));
}

const LONG_LITERAL_SOURCE: &str = r#"import Foundation

final class LongLiteral {
    private let data = LITERAL
    private var parts: [String] = []

    func run(_ input: String, other: Any?) -> Bool {
        parts.append(LITERAL)
        parts.append(LITERAL + input)
        if input == LITERAL || other == nil {
            return input.contains(LITERAL)
        }
        print(String(format: LITERAL, input))
        let url = URL(string: LITERAL)
        return send(LITERAL) && send(LITERAL.utf8) && data.isEmpty && url != nil
    }

    private func send(_ value: Any) -> Bool {
        return "\(value)" != LITERAL
    }
}
"#;

/// Every ported Swift rule reads a very long string literal without running out of stack, as
/// `SwiftLongLiteralRulesTest` checks for 0.12.x.
#[test]
fn every_swift_rule_reads_a_very_long_string_literal() {
    let registry = CheckRegistry::new(swift_providers(parse_fragment)).expect("registry");
    let known: Vec<String> = registry.names().iter().map(|n| (*n).to_owned()).collect();
    let rules: Vec<RuleDefinition> = rules()
        .into_iter()
        .filter(|rule| {
            let check = check_of(rule);
            check.is_empty() || check == "forbidden-node" || known.contains(&check)
        })
        .collect();
    let literal = format!("\"{}\"", "a\\n".repeat(100_000));
    let text = LONG_LITERAL_SOURCE.replace("LITERAL", &literal);
    let unit = SourceUnit::new("LongLiteral.swift", AnalysisLanguage::Swift, &text).expect("unit");
    let engine = engine(registry);
    let result = engine.0.run(std::slice::from_ref(&unit), &engine.1, &rules);
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    assert!(result.findings().iter().all(|f| f.rule_id() != "syntax"));
}

/// A `TYPES` rule reports no `high` finding and no finding for a type it cannot resolve, when it has no
/// type fact (#1030, owner decision 2026-12-11: partial type facts stay silent): it runs its first violating fixture that reports, with no facts, and must
/// report exactly the `line:column:low` lines of `expected-unknown-type.txt` (a rule that reports nothing has no file).
/// `WARD_UNKNOWN_TYPE_WRITE=1` writes the files from what the rules report now.
#[test]
fn a_swift_types_rule_reports_nothing_but_listed_low_findings_when_the_type_is_unknown() {
    run_unknown_type(&swift(), &types_rules(rules()), &repository());
}
