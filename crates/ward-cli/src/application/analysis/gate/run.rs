//! Running the rules: the type facts and project files they read, and the engine passes over the units.
use super::architecture::general_rules;
use super::AnalysisGate;
use super::scope::excluded;
use crate::application::analysis::{ArchitectureFile, LanguageTypeFacts};
use crate::domain::config::WardError;
use crate::domain::gate::FileCounts;
use crate::domain::minified;
use crate::domain::partial::Focus;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{finding_order, AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, DependencySupport};
use ward_analysis_engine::application::rule::{FaultedRun, FrontendSupport, RuleEngine, StageInputs, languages_read_with, name_only_patterns, release};
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleDefinition, RuleExecutionError, RuleRunResult};

impl AnalysisGate {
    /// What the check runs: the whole check, or after an edit only the edited files (see
    /// [`Self::edited_run`]).
    /// Gives the run, the files counted and how many project rules wait for the full check.
    pub(super) fn analyse(&self, root: &Path, sources: (&[SourceUnit], &ProjectFiles), rules: &[RuleDefinition], set: &RuleSet, extras: (&ArchitectureFile, &[LanguageTypeFacts])) -> (RuleRunResult, FileCounts, usize) {
        let (units, project) = sources;
        let (architecture, all_typed) = extras;
        let faulted = self.toolkit.faults.run(self.toolkit.caches.open(root, &self.settings.cache));
        let cache = faulted.cache();
        let mut index = self.toolkit.engine.phase("project index", || self.index(root, units, (rules, &typed_by_rules(all_typed, rules), set), &cache));
        let edited = if let Focus::Analyse(paths) = &self.focus { paths.as_slice() } else { &[] };
        // Decided before the digests read what the files declare, so that the load goes beside them.
        let loads = self.toolkit.engine.early_loads((&index.frontends, rules), units, edited);
        let (engine, run, findings, counts, waiting) = loads.beside(|| {
            index.frontends = keyed_on_faults(std::mem::take(&mut index.frontends), &faulted);
            let engine = self.toolkit.engine.clone().with_dependencies(index.dependencies.clone());
            let version = project_version(&self.toolkit.version, &index.frontends);
            let inputs = StageInputs { cache: cache.as_ref(), version: &version, release: &self.toolkit.version, extra: "", units, frontends: &index.frontends };
            let (run, findings, counts, waiting) = if let Focus::Analyse(paths) = &self.focus {
                self.edited_run(paths, &engine, &inputs, rules, architecture)
            } else {
                let (run, findings, counts) = self.full_run(&engine, root, &inputs, &index, rules, (project, architecture));
                (run, findings, counts, 0)
            };
            (engine, run, findings, counts, waiting)
        });
        engine.phase("cache write", || if edited.is_empty() { cache.finish() } else { cache.finish_after_edit() });
        let mut findings = RuleEngine::without_declared(findings, units, &index.frontends);
        findings.sort_by(finding_order);
        findings.dedup();
        let kept = self.in_scope(self.focused(ward_native_gates::application::target_version::for_target(excluded(findings, set), set, root, self.toolkit.targets.as_ref())));
        // A file that an index went on without was not checked in full, so it fails the run.
        let errors = each_once(run.execution_errors(), faulted.errors());
        let result = RuleRunResult::new(kept, errors, run.not_run().to_vec());
        // The engine shares the dependency analyses, so it goes first and the index is the last
        // owner of what it holds. The cache is finished, and no drop of an index or of a run does
        // more than free memory.
        drop(engine);
        release((index, run));
        (result, counts, waiting)
    }

    /// The manifests the project checks read, the frontends that know the project and the
    /// dependency analyses of its languages.
    fn index(&self, root: &Path, units: &[SourceUnit], (rules, typed, set): (&[RuleDefinition], &[LanguageTypeFacts], &RuleSet), cache: &Arc<dyn AnalysisCache>) -> Index {
        let toolkit = &self.toolkit;
        let dependencies: Vec<DependencySupport> = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(root, units)).collect();
        let read = self.languages_read(units, &dependencies, rules);
        let mut names: BTreeSet<String> = toolkit.frontends.iter().flat_map(|support| support.manifests().iter().cloned()).collect();
        let name_only = self.name_only_patterns(units, &dependencies, rules);
        names.extend(name_only.iter().map(|pattern| (*pattern).to_owned()));
        // Each language's analyses also know the classes and names the other files declare.
        let files = self.sources.manifests(root, &names);
        // The files read for their names alone are kept apart: only the symbols stage reads them,
        // so only its key holds them. One counts only where a source file of its folder would.
        let (mut named, files): (BTreeMap<String, String>, BTreeMap<String, String>) = files.into_iter().partition(|(path, _)| name_only.iter().any(|pattern| path.ends_with(&pattern[1..])));
        named.retain(|path, _| !set.global_excludes().excludes(path) && !minified::vendored_path(path));
        let frontends: Vec<FrontendSupport> = toolkit.frontends.iter().map(|support| {
            let typed = with_types(support, typed).with_faults(toolkit.faults.clone());
            // A support's index is read only for the units of its own language: each parses what it needs of
            // the others itself (the Java facts the Kotlin files and the reverse, the TypeScript and
            // JavaScript lowering both). So a language without files is not indexed; its support keeps its
            // capabilities, and only the indexes built are timed and logged (#1336).
            if !read.contains(&support.language()) {
                return typed;
            }
            toolkit.engine.phase(&format!("project index: {:?}", support.language()), || typed.with_work(toolkit.engine.file_work()).with_cache(Arc::clone(cache)).for_units(units, &files, toolkit.engine.limit()))
        }).collect();
        Index { files, named, frontends, dependencies }
    }

    /// The patterns of the files that no rule analyses and whose used names a rule of this run
    /// reads: none after an edit, which runs no rule over the whole project, and none for a
    /// language the project has no source of.
    fn name_only_patterns(&self, units: &[SourceUnit], dependencies: &[DependencySupport], rules: &[RuleDefinition]) -> BTreeSet<&'static str> {
        if matches!(self.focus, Focus::Analyse(_)) {
            return BTreeSet::new();
        }
        let present: BTreeSet<AnalysisLanguage> = units.iter().map(SourceUnit::language).collect();
        let written: Vec<DependencySupport> = dependencies.iter().filter(|support| present.contains(&support.language)).cloned().collect();
        name_only_patterns(rules, &written)
    }

    /// The languages whose files the check reads: every language that the project has files of, and
    /// after an edit those of them that are read together with the languages of the edited files
    /// (#1406).
    fn languages_read(&self, units: &[SourceUnit], dependencies: &[DependencySupport], rules: &[RuleDefinition]) -> BTreeSet<AnalysisLanguage> {
        let present: BTreeSet<AnalysisLanguage> = units.iter().map(SourceUnit::language).collect();
        let Focus::Analyse(paths) = &self.focus else { return present };
        let edited = units.iter().filter(|unit| paths.iter().any(|path| path == unit.path())).map(SourceUnit::language);
        languages_read_with(dependencies, rules, edited).intersection(&present).copied().collect()
    }

    /// What 0.12.x's gate runs: the per-unit rules through the result cache, then the rules over the
    /// whole project (project rules, unused definitions and import cycles from the summaries,
    /// duplicate code). The cache key of a unit holds the project's digest and what the unit
    /// follows into other files. Gives the run, every finding and the files counted.
    fn full_run(&self, engine: &RuleEngine, root: &Path, inputs: &StageInputs, index: &Index, rules: &[RuleDefinition], project: (&ProjectFiles, &ArchitectureFile)) -> (RuleRunResult, Vec<AnalysisFinding>, FileCounts) {
        let (manifests, architecture) = project;
        // What the run reads besides the units: manifests, project files and the layout each language resolves files with.
        let layout: String = self.toolkit.dependencies.iter().map(|adapters| adapters.layout_digest(root, inputs.units)).collect();
        let extra = sha256(&format!("{:?}{manifests:?}{layout}", index.files));
        let inputs = StageInputs { extra: &extra, ..*inputs };
        // Before the per-file run: its tokens are freed before the compiler facts of the run fill the memory, so they add nothing to its peak.
        let duplicates = engine.phase("duplicate code", || engine.run_duplicates_cached(&inputs, rules));
        let cached = engine.phase("rule run", || engine.run_cached(&inputs, rules));
        log::debug!("event=ward-gate-cache analyzed={} cached={}", cached.analyzed, cached.cached);
        let run = cached.result;
        let (findings, stage_errors) = engine.phase("project rules", || {
            let mut findings = run.findings().to_vec();
            // The architecture rules read only the dependency edges, so only the symbols pass gets them.
            let symbols: Vec<RuleDefinition> = rules.iter().cloned().chain(self.architecture_rules()).chain(general_rules(architecture)).collect();
            let (project_findings, project_errors) = engine.run_project_cached(&inputs, rules, manifests);
            findings.extend(project_findings);
            let (read, digest) = with_named(&index.files, &index.named, inputs.extra);
            let (symbol_findings, architecture_errors) = engine.run_symbols_cached(&StageInputs { extra: &digest, ..inputs }, &index.dependencies, &symbols, &read);
            findings.extend(symbol_findings);
            findings.extend(duplicates.0);
            (findings, [duplicates.1, project_errors, architecture_errors].concat())
        });
        let errors = each_once(run.execution_errors(), stage_errors);
        let counts = FileCounts { analysed: cached.analyzed, from_cache: cached.cached };
        (RuleRunResult::new(Vec::new(), errors, run.not_run().to_vec()), findings, counts)
    }

    /// The per-unit rules over the edited files alone. No duplicate code and no rule over the whole
    /// project runs: the full check runs them, and the run says how many those are, the
    /// architecture rules of the check included.
    fn edited_run(&self, paths: &[String], engine: &RuleEngine, inputs: &StageInputs, rules: &[RuleDefinition], architecture: &ArchitectureFile) -> (RuleRunResult, Vec<AnalysisFinding>, FileCounts, usize) {
        let cached = engine.phase("rule run", || engine.run_edited(inputs, rules, paths));
        log::debug!("event=ward-gate-cache analyzed={} cached={}", cached.analyzed, cached.cached);
        let findings = cached.result.findings().to_vec();
        let counts = FileCounts { analysed: cached.analyzed, from_cache: cached.cached };
        let mut waiting = cached.waiting;
        if cached.analyzed + cached.cached > 0 {
            let own: Vec<RuleDefinition> = self.architecture_rules().into_iter().chain(general_rules(architecture)).collect();
            waiting.extend(engine.waiting_rules(&own));
        }
        (cached.result, findings, counts, waiting.len())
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

/// `frontends` whose digests, and with them the keys of the run, hold the files that their indexes
/// went on without. Some index only for their digest, so each is taken once before the run is
/// sealed.
fn keyed_on_faults(frontends: Vec<FrontendSupport>, faulted: &FaultedRun) -> Vec<FrontendSupport> {
    let digested = frontends.iter().filter(|support| !support.project_digest().is_empty()).count();
    log::debug!("event=project-digests languages={digested}");
    let lacking = faulted.seal();
    frontends.into_iter().map(|support| support.lacking(&lacking)).collect()
}

/// The project files that the symbols stage reads and their digest: those of every stage, and the
/// `named` files that only this one reads.
fn with_named<'f>(files: &'f BTreeMap<String, String>, named: &BTreeMap<String, String>, digest: &str) -> (Cow<'f, BTreeMap<String, String>>, String) {
    if named.is_empty() {
        return (Cow::Borrowed(files), digest.to_owned());
    }
    let mut read = files.clone();
    read.extend(named.iter().map(|(path, text)| (path.clone(), text.clone())));
    (Cow::Owned(read), sha256(&format!("{digest}{named:?}")))
}

/// What the gate reads of the project before it runs a rule.
struct Index {
    files: BTreeMap<String, String>,
    /// The files that no rule analyses and whose used names the unused-definition rules read.
    named: BTreeMap<String, String>,
    frontends: Vec<FrontendSupport>,
    dependencies: Vec<DependencySupport>,
}

/// Whether a rule of `rules` reads the types of one of `languages`.
pub(super) fn asks_types(rules: &[RuleDefinition], languages: &[AnalysisLanguage]) -> bool {
    rules.iter().any(|rule| rule.reads_types() && languages.iter().any(|language| rule.languages().contains(language)))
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

/// The errors of the files of a run, then those of its stages that are not among them: a file that
/// a parser fails on in both is one error.
fn each_once(run: &[RuleExecutionError], stages: Vec<RuleExecutionError>) -> Vec<RuleExecutionError> {
    let mut errors = run.to_vec();
    for error in stages {
        if !errors.contains(&error) {
            errors.push(error);
        }
    }
    errors
}
