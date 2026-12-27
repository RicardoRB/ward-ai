//! Running the rules: the type facts and project files they read, and the engine passes over the units.
use super::architecture::general_rules;
use super::AnalysisGate;
use super::scope::excluded;
use crate::application::analysis::{ArchitectureFile, LanguageTypeFacts};
use crate::domain::config::WardError;
use crate::domain::gate::FileCounts;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{finding_order, AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::DependencySupport;
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine, StageInputs};
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleCapability, RuleDefinition, RuleRunResult};

impl AnalysisGate {
    /// What 0.12.x's gate runs: the per-unit rules through the result cache, then the rules over the
    /// whole project (project rules, unused definitions and import cycles from the summaries,
    /// duplicate code). The cache key of a unit holds the project's digest and what the unit
    /// follows into other files.
    pub(super) fn analyse(&self, root: &Path, sources: (&[SourceUnit], &ProjectFiles), rules: &[RuleDefinition], set: &RuleSet, extras: (&ArchitectureFile, &[LanguageTypeFacts])) -> (RuleRunResult, FileCounts) {
        let (units, project) = sources;
        let (architecture, all_typed) = extras;
        let typed = &typed_by_rules(all_typed, rules);
        let toolkit = &self.toolkit;
        let names: BTreeSet<String> = toolkit.frontends.iter().flat_map(|support| support.manifests().iter().cloned()).collect();
        let cache = toolkit.caches.open(root, &self.settings.cache);
        let (files, frontends, dependencies) = toolkit.engine.phase("project index", || {
            // Each language's analyses also know the classes and names the other files declare.
            let files = self.sources.manifests(root, &names);
            let frontends: Vec<FrontendSupport> = toolkit.frontends.iter().map(|support| {
                let typed = with_types(support, typed);
                // A support's index is read only for the units of its own language: each parses what it needs of
                // the others itself (the Java facts the Kotlin files and the reverse, the TypeScript and
                // JavaScript lowering both). So a language without files is not indexed; its support keeps its
                // capabilities, and only the indexes built are timed and logged (#1336).
                if !units.iter().any(|unit| unit.language() == support.language()) {
                    return typed;
                }
                toolkit.engine.phase(&format!("project index: {:?}", support.language()), || typed.with_work(toolkit.engine.file_work()).with_cache(Arc::clone(&cache)).for_units(units, &files, toolkit.engine.limit()))
            }).collect();
            let dependencies: Vec<DependencySupport> = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(root, units)).collect();
            (files, frontends, dependencies)
        });
        let engine = toolkit.engine.clone().with_dependencies(dependencies.clone());
        let version = project_version(&toolkit.version, &frontends);
        // What the run reads besides the units: manifests, project files and the layout each language resolves files with.
        let layout: String = toolkit.dependencies.iter().map(|adapters| adapters.layout_digest(root, units)).collect();
        let extra = sha256(&format!("{files:?}{project:?}{layout}"));
        let inputs = StageInputs { cache: cache.as_ref(), version: &version, release: &toolkit.version, extra: &extra, units, frontends: &frontends };
        // Before the per-file run: its tokens are freed before the compiler facts of the run fill the memory, so they add nothing to its peak.
        let duplicates = engine.phase("duplicate code", || engine.run_duplicates_cached(&inputs, rules));
        let cached = engine.phase("rule run", || engine.run_cached(&inputs, rules));
        log::debug!("event=ward-gate-cache analyzed={} cached={}", cached.analyzed, cached.cached);
        let run = cached.result;
        let (findings, architecture_errors) = engine.phase("project rules", || {
            let mut findings = run.findings().to_vec();
            // The architecture rules read only the dependency edges, so only the symbols pass gets them.
            let symbols: Vec<RuleDefinition> = rules.iter().cloned().chain(self.architecture_rules()).chain(general_rules(architecture)).collect();
            findings.extend(engine.run_project_cached(&inputs, rules, project));
            let (symbol_findings, architecture_errors) = engine.run_symbols_cached(&inputs, &dependencies, &symbols, &files);
            findings.extend(symbol_findings);
            findings.extend(duplicates);
            (findings, architecture_errors)
        });
        engine.phase("cache write", || cache.finish());
        let mut findings = RuleEngine::without_declared(findings, units, &frontends);
        findings.sort_by(finding_order);
        findings.dedup();
        let kept = self.in_scope(self.focused(ward_native_gates::application::target_version::for_target(excluded(findings, set), set, root, self.toolkit.targets.as_ref())));
        let errors = run.execution_errors().iter().cloned().chain(architecture_errors).collect();
        (RuleRunResult::new(kept, errors, run.not_run().to_vec()), FileCounts { analysed: cached.analyzed, from_cache: cached.cached })
    }

    /// The native type facts of the project; those of Java also read the classes of the check's
    /// `java-classpath` file, which must be readable.
    ///
    /// Only the adapters of a language whose types a rule of `rules` reads are built: a run of
    /// other languages does no work for the rest, such as opening the JDK image for a C# project.
    /// A check that names a `java-classpath` file builds them all, so the file is always read.
    pub(super) fn type_facts(&self, root: &Path, rules: &[RuleDefinition]) -> Result<Vec<LanguageTypeFacts>, String> {
        let mut typed = Vec::new();
        let configured = self.settings.java_classpath.is_some();
        for adapters in self.toolkit.type_facts.iter().filter(|adapters| configured || asks_types(rules, adapters.languages())) {
            match &self.settings.java_classpath {
                Some(file) => typed.extend(adapters.for_classpath(root, file).map_err(|error| format!("[checks.{}] {}", self.name, error.0))?),
                None => typed.extend(adapters.for_project(root)),
            }
        }
        Ok(typed)
    }

    /// The manifest files the project checks read; none without a manifest reader.
    pub(super) fn project_files(&self, root: &Path) -> Result<ProjectFiles, WardError> {
        self.manifests.as_ref().map_or_else(|| Ok(ProjectFiles::empty()), |manifests| manifests.read(root, &self.toolkit.manifests()))
    }
}

/// Whether a rule of `rules` reads the types of one of `languages`.
pub(super) fn asks_types(rules: &[RuleDefinition], languages: &[AnalysisLanguage]) -> bool {
    rules.iter().any(|rule| rule.capability() == RuleCapability::Types && languages.iter().any(|language| rule.languages().contains(language)))
}

/// The type facts of the languages that a rule of `rules` reads types of: the others get none, so
/// a project read for facts that no rule asks for costs nothing.
pub(super) fn typed_by_rules(typed: &[LanguageTypeFacts], rules: &[RuleDefinition]) -> Vec<LanguageTypeFacts> {
    typed.iter().filter(|(language, _)| asks_types(rules, std::slice::from_ref(language))).cloned().collect()
}

/// The frontend with the native type facts of its language, when the project has some.
pub(super) fn with_types(support: &FrontendSupport, typed: &[LanguageTypeFacts]) -> FrontendSupport {
    typed.iter().find(|(language, _)| *language == support.language()).map_or_else(|| support.clone(), |(_, facts)| support.clone().with_type_facts(Arc::clone(facts)))
}

/// The engine version joined with the project digest of each language, so a result of the whole
/// project or run is not reused after the classes or names the project declares change. A unit is
/// keyed on the digest of its own language alone.
fn project_version(engine: &str, frontends: &[FrontendSupport]) -> String {
    let digest: Vec<&str> = frontends.iter().map(FrontendSupport::project_digest).collect();
    if digest.iter().all(|digest| digest.is_empty()) { engine.to_owned() } else { format!("{engine}+{}", sha256(&digest.join("|"))) }
}
