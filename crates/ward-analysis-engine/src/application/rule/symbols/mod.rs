//! The rules that read the summaries of the whole project: unused definitions and import cycles.
//! Every file is summarized once, the language resolves the summaries into dependency edges, and
//! each rule reads what it needs.

mod accessibility;
pub mod architecture;
mod cyclic;
mod general;
pub(in crate::application::rule) mod summary_cache;
mod unique_annotation;
mod unused;

use super::body::RuleBody;
use super::frontend::FrontendSupport;
use crate::domain::rule::{RuleDefinition, RuleExecutionError};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, FileSummary, SourceUnit};
use ward_analysis_api::domain::port::{DependencyResolver, DependencySupport, OutsideReads};

/// Whether `rule` reads the summaries of the project: its check is `unused-definition` or
/// `cyclic-import`.
#[must_use]
pub fn is_symbols_rule(rule: &RuleDefinition) -> bool {
    unused::is_rule(rule) || accessibility::is_rule(rule) || cyclic::is_rule(rule)
}

/// Whether `run` evaluates `rule`: a symbols check, an architecture rule or a general rule.
pub(super) fn is_chosen(rule: &RuleDefinition) -> bool {
    is_symbols_rule(rule) && has_check(rule) || architecture::is_rule(rule) || general::is_rule(rule)
}

/// The findings of the symbols rules among `rules`, over the summaries of `units`; `files` are the
/// other files of the project (templates) by path.
/// The general architecture rules also say why one cannot be evaluated.
pub(super) fn run(
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
    rules: &[RuleDefinition],
    files: &BTreeMap<String, String>,
) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>) {
    run_over(units, dependencies, rules, files, &summaries(units, frontends, dependencies))
}

/// The cross-file part of `run`: the rules over summaries already made.
pub(super) fn run_over(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    rules: &[RuleDefinition],
    files: &BTreeMap<String, String>,
    summaries: &BTreeMap<String, FileSummary>,
) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>) {
    let chosen: Vec<&RuleDefinition> = rules.iter().filter(|rule| is_chosen(rule)).collect();
    if chosen.is_empty() {
        return (Vec::new(), Vec::new());
    }
    join(units, dependencies, &chosen, files, summaries)
}

fn join(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    chosen: &[&RuleDefinition],
    files: &BTreeMap<String, String>,
    summaries: &BTreeMap<String, FileSummary>,
) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>) {
    let t = std::time::Instant::now();
    let edges = edges(units, dependencies, summaries);
    log::debug!("event=TIMING step=edges ms={}", t.elapsed().as_millis());
    let t = std::time::Instant::now();
    let unused: Vec<&RuleDefinition> = chosen
        .iter()
        .copied()
        .filter(|r| unused::is_rule(r))
        .collect();
    let mut findings = unused::findings(&unused, summaries, files);
    log::debug!("event=TIMING step=unused ms={}", t.elapsed().as_millis());
    let t = std::time::Instant::now();
    // The accessibility rules ask for the module of every file that spells a public name, so the
    // language of a path is looked up, not searched for.
    let languages: HashMap<&str, AnalysisLanguage> = units.iter().map(|unit| (unit.path(), unit.language())).collect();
    let module_of = |path: &str| {
        let language = *languages.get(path)?;
        dependencies.iter().find(|support| support.language == language)?.resolver.module_of(path)
    };
    for rule in chosen.iter().filter(|rule| accessibility::is_rule(rule)) {
        findings.extend(accessibility::findings(rule, summaries, &module_of));
    }
    log::debug!("event=TIMING step=access ms={}", t.elapsed().as_millis());
    let t = std::time::Instant::now();
    for rule in chosen.iter().filter(|rule| cyclic::is_rule(rule)) {
        findings.extend(cyclic::findings(rule, &edges));
    }
    for rule in chosen.iter().filter(|rule| architecture::is_rule(rule)) {
        findings.extend(architecture::findings(rule, &edges));
    }
    let project = general::ProjectView::new(units, summaries, &edges);
    let mut errors = Vec::new();
    for rule in chosen.iter().filter(|rule| general::is_rule(rule)) {
        findings.extend(general::findings(rule, &project));
        errors.extend(general::errors(rule, &project));
    }
    (findings, errors)
}

/// The rule body names a check that is one of the symbols checks; Swift names its own.
fn has_check(rule: &RuleDefinition) -> bool {
    RuleBody::parse(rule.body())
        .and_then(|body| body.required("check").map_err(|error| error.for_check("")))
        .is_ok_and(|check| matches!(check.as_str(), "unused-definition" | "swift-unused-definition" | "cyclic-import"))
}

/// The summary of each unit of a language that has dependency support; a unit that does not parse
/// has none.
pub(in crate::application::rule) fn summaries(
    units: &[SourceUnit],
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
) -> BTreeMap<String, FileSummary> {
    let mut summaries = BTreeMap::new();
    for unit in units {
        if let Some(summary) = summary_of(unit, frontends, dependencies) {
            summaries.insert(unit.path().to_owned(), summary);
        }
    }
    summaries
}

/// The summary of one unit: none when its language has no dependency support or it does not parse.
/// This is the per-file work of the stage.
fn summary_of(
    unit: &SourceUnit,
    frontends: &[FrontendSupport],
    dependencies: &[DependencySupport],
) -> Option<FileSummary> {
    let support = dependencies.iter().find(|d| d.language == unit.language())?;
    let frontend = frontends.iter().find(|f| f.language() == unit.language())?;
    let parsed = frontend.parse(unit)?;
    parsed.diagnostics.is_empty().then(|| support.summarizer.summarize(unit, &parsed.tree))
}

/// The dependency edges between the files of `units`, as the languages resolve their summaries. A
/// resolver that several languages share (Java and Kotlin) is called once with all their files.
pub(in crate::application::rule) fn edges(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    summaries: &BTreeMap<String, FileSummary>,
) -> Vec<ward_analysis_api::domain::ir::DependencyEdge> {
    edges_of(units, dependencies, summaries, |resolver, found| resolver.resolve(found))
}

/// The edges along which the taint rules read other files.
pub(in crate::application::rule) fn flow_edges(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    summaries: &BTreeMap<String, FileSummary>,
) -> Vec<ward_analysis_api::domain::ir::DependencyEdge> {
    edges_of(units, dependencies, summaries, |resolver, found| resolver.flow_edges(found))
}

/// [`DependencyResolver::outside_reads`] of every resolver, over the summaries of its languages;
/// only for the units at `wanted` when it is given.
pub(in crate::application::rule) fn outside_reads(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    summaries: &BTreeMap<String, FileSummary>,
    wanted: Option<&BTreeSet<String>>,
) -> OutsideReads {
    let mut found = OutsideReads::default();
    for (resolver, languages) in resolver_groups(dependencies) {
        let summaries = summaries_of(units, &languages, summaries);
        let read = match wanted {
            Some(wanted) => resolver.outside_reads_of(&summaries, wanted),
            None => resolver.outside_reads(&summaries),
        };
        found.files.extend(read.files);
        found.record.push_str(&read.record);
    }
    found
}

/// Whether what every resolver recorded in `record` still holds.
pub(in crate::application::rule) fn outside_unchanged(dependencies: &[DependencySupport], record: &str) -> bool {
    resolver_groups(dependencies).into_iter().all(|(resolver, _)| resolver.outside_unchanged(record))
}

/// The summaries of the units of `languages`.
fn summaries_of(units: &[SourceUnit], languages: &[AnalysisLanguage], summaries: &BTreeMap<String, FileSummary>) -> Vec<FileSummary> {
    units
        .iter()
        .filter(|unit| languages.contains(&unit.language()))
        .filter_map(|unit| summaries.get(unit.path()).cloned())
        .collect()
}

fn edges_of(
    units: &[SourceUnit],
    dependencies: &[DependencySupport],
    summaries: &BTreeMap<String, FileSummary>,
    link: impl Fn(&dyn DependencyResolver, &[FileSummary]) -> Vec<ward_analysis_api::domain::ir::DependencyEdge>,
) -> Vec<ward_analysis_api::domain::ir::DependencyEdge> {
    resolver_groups(dependencies)
        .into_iter()
        .flat_map(|(resolver, languages)| link(resolver.as_ref(), &summaries_of(units, &languages, summaries)))
        .collect()
}

/// Each distinct resolver with the languages it is registered for, in registration order.
fn resolver_groups(
    dependencies: &[DependencySupport],
) -> Vec<(&Arc<dyn DependencyResolver>, Vec<AnalysisLanguage>)> {
    let mut groups: Vec<(&Arc<dyn DependencyResolver>, Vec<AnalysisLanguage>)> = Vec::new();
    for support in dependencies {
        match groups.iter_mut().find(|(resolver, _)| Arc::ptr_eq(resolver, &support.resolver)) {
            Some((_, languages)) => languages.push(support.language),
            None => groups.push((&support.resolver, vec![support.language])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use ward_analysis_api::domain::ir::{DependencyEdge, SyntaxNode};
    use ward_analysis_api::domain::port::FileSummarizer;

    /// Records the paths of each call.
    #[derive(Default)]
    struct Recording(Mutex<Vec<Vec<String>>>);

    impl DependencyResolver for Recording {
        fn resolve(&self, summaries: &[FileSummary]) -> Vec<DependencyEdge> {
            let paths = summaries.iter().map(|summary| summary.path.clone()).collect();
            self.0.lock().expect("calls").push(paths);
            Vec::new()
        }
    }

    struct Nothing;

    impl FileSummarizer for Nothing {
        fn summarize(&self, unit: &SourceUnit, _tree: &SyntaxNode) -> FileSummary {
            FileSummary::declarations(unit.path(), Vec::new(), Vec::new(), Vec::new())
        }
    }

    fn support(language: AnalysisLanguage, resolver: &Arc<Recording>) -> DependencySupport {
        let resolver: Arc<dyn DependencyResolver> = resolver.clone();
        DependencySupport {
            language,
            summarizer: Arc::new(Nothing),
            resolver,
        }
    }

    #[test]
    fn a_resolver_shared_by_two_languages_is_called_once_with_the_files_of_both() {
        let jvm = Arc::new(Recording::default());
        let python = Arc::new(Recording::default());
        let supports = [
            support(AnalysisLanguage::Java, &jvm),
            support(AnalysisLanguage::Python, &python),
            support(AnalysisLanguage::Kotlin, &jvm),
        ];
        let units = [
            SourceUnit::new("A.java", AnalysisLanguage::Java, "class A {}").expect("unit"),
            SourceUnit::new("b.py", AnalysisLanguage::Python, "x = 1").expect("unit"),
            SourceUnit::new("C.kt", AnalysisLanguage::Kotlin, "class C").expect("unit"),
        ];
        let summaries = units
            .iter()
            .map(|unit| {
                let summary = FileSummary::declarations(unit.path(), Vec::new(), Vec::new(), Vec::new());
                (unit.path().to_owned(), summary)
            })
            .collect();
        edges(&units, &supports, &summaries);
        assert_eq!(*jvm.0.lock().expect("calls"), [vec!["A.java".to_owned(), "C.kt".to_owned()]]);
        assert_eq!(*python.0.lock().expect("calls"), [vec!["b.py".to_owned()]]);
    }
}
