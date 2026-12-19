//! The `ward` gate: chooses the rules of the check, runs them over the project's source units and
//! reports the findings.

use super::ports::{is_script, ArchitectureFile, LanguageTypeFacts, ProjectManifests, RuleConfigurationFiles, RuleToolkit, SourceUnits, TooLarge};
use crate::domain::config::WardError;
use super::results;
use super::suppressed;
use crate::domain::config::AnalysisSettings;
use crate::domain::gate::{FileCounts, GateResult, GateStatus, QualityGate, SkippedFile};
use crate::domain::minified;
use crate::domain::oversize;
use crate::domain::project::Project;
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, AnalysisSeverity, SourceUnit, finding_order};
use ward_analysis_api::domain::port::{AnalysisCache, DependencySupport, NodeCount};
use ward_analysis_engine::application::rule::{architecture, FrontendSupport, RuleEngine, StageInputs, CYCLES, INDEPENDENCE, LAYERS};
use ward_analysis_engine::application::selection::{bundled_conflicts, RuleSet};
use ward_analysis_engine::domain::check::Sources;
use ward_analysis_engine::domain::rule::architecture::{self as general, ArchitectureRule, ConstraintKind};
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleCapability, RuleDefinition, RuleExecutionError, RuleRunResult};

/// The findings of the `ward` rules of one check; with `focus` only those in the edited files.
pub struct AnalysisGate {
    name: String,
    settings: AnalysisSettings,
    focus: Vec<String>,
    toolkit: Rc<RuleToolkit>,
    sources: Rc<dyn SourceUnits>,
    configurations: Rc<dyn RuleConfigurationFiles>,
    openapi: bool,
    manifests: Option<Rc<dyn ProjectManifests>>,
}

impl AnalysisGate {
    pub fn new(
        name: &str,
        settings: AnalysisSettings,
        focus: &[String],
        toolkit: Rc<RuleToolkit>,
        files: (Rc<dyn SourceUnits>, Rc<dyn RuleConfigurationFiles>),
    ) -> AnalysisGate {
        AnalysisGate { name: name.to_owned(), settings, focus: focus.to_vec(), toolkit, sources: files.0, configurations: files.1, openapi: false, manifests: None }
    }

    /// Runs only the OpenAPI rules the rule file chooses, as `openapi-lint` does; by default the
    /// OpenAPI rules are left out, since they read one specification, not the source files.
    pub fn only_openapi(mut self) -> AnalysisGate {
        self.openapi = true;
        self
    }

    /// The same gate handing the project checks the manifest files `manifests` reads, such as
    /// `package.json`.
    pub fn with_manifests(mut self, manifests: Rc<dyn ProjectManifests>) -> AnalysisGate {
        self.manifests = Some(manifests);
        self
    }

    /// The rules of the check: the file selects and tunes them, else the check's own list, else all.
    fn rule_set(&self, root: &Path) -> Result<RuleSet, Vec<String>> {
        let catalog = &self.toolkit.catalog;
        let set = match self.configurations.read(root, self.settings.rules_file.as_deref()) {
            Some(file) if !self.settings.rules.is_empty() => return Err(vec![listed_with_file(&self.name, file.name())]),
            Some(file) => RuleSet::resolve(&file, catalog, bundled_conflicts()),
            None => RuleSet::of(self.listed(catalog)?),
        };
        if set.problems().is_empty() { Ok(set) } else { Err(set.problems().to_vec()) }
    }

    fn runs(&self, rule: &RuleDefinition) -> bool {
        rule.languages().contains(&AnalysisLanguage::OpenApi) == self.openapi
    }

    fn listed(&self, catalog: &[RuleDefinition]) -> Result<Vec<RuleDefinition>, Vec<String>> {
        if self.settings.rules.is_empty() {
            return Ok(catalog.to_vec());
        }
        self.settings
            .rules
            .iter()
            .map(|id| catalog.iter().find(|rule| rule.id() == id).cloned().ok_or_else(|| vec![unknown(&self.name, id, catalog)]))
            .collect()
    }

    /// What 0.12.x's gate runs: the per-unit rules through the result cache, then the rules over the
    /// whole project (project rules, unused definitions and import cycles from the summaries,
    /// duplicate code). The cache key of a unit holds the project's digest and what the unit
    /// follows into other files.
    fn analyse(&self, root: &Path, sources: (&[SourceUnit], &ProjectFiles), rules: &[RuleDefinition], set: &RuleSet, extras: (&ArchitectureFile, &[LanguageTypeFacts])) -> (RuleRunResult, FileCounts) {
        let (units, project) = sources;
        let (architecture, all_typed) = extras;
        let typed = &typed_by_rules(all_typed, rules);
        let toolkit = &self.toolkit;
        let names: BTreeSet<String> = toolkit.frontends.iter().flat_map(|support| support.manifests().iter().cloned()).collect();
        let cache = toolkit.caches.open(root, &self.settings.cache);
        let (files, frontends, dependencies) = toolkit.engine.phase("project index", || {
            // Each language's analyses also know the classes and names the other files declare.
            let files = self.sources.manifests(root, &names);
            let frontends: Vec<FrontendSupport> = toolkit.frontends.iter().map(|support| toolkit.engine.phase(&format!("project index: {:?}", support.language()), || with_types(support, typed).with_work(toolkit.engine.file_work()).with_cache(Arc::clone(&cache)).for_units(units, &files, toolkit.engine.limit()))).collect();
            let dependencies: Vec<DependencySupport> = toolkit.dependencies.iter().flat_map(|adapters| adapters.for_project(root, units)).collect();
            (files, frontends, dependencies)
        });
        let engine = toolkit.engine.clone().with_dependencies(dependencies.clone());
        let cached = engine.run_cached(units, &frontends, rules, cache.as_ref(), &project_version(&toolkit.version, &frontends));
        log::debug!("event=ward-gate-cache analyzed={} cached={}", cached.analyzed, cached.cached);
        let run = cached.result;
        let version = project_version(&toolkit.version, &frontends);
        let (findings, architecture_errors) = engine.phase("project rules", || {
            let mut findings = run.findings().to_vec();
            // The architecture rules read only the dependency edges, so only the symbols pass gets them.
            let symbols: Vec<RuleDefinition> = rules.iter().cloned().chain(self.architecture_rules()).chain(general_rules(architecture)).collect();
            // What the stages read besides the units: manifests, project files and the layout each language resolves files with.
            let layout: String = toolkit.dependencies.iter().map(|adapters| adapters.layout_digest(root, units)).collect();
            let extra = sha256(&format!("{files:?}{project:?}{layout}"));
            let inputs = StageInputs { cache: cache.as_ref(), version: &version, extra: &extra, units, frontends: &frontends };
            findings.extend(engine.run_project_cached(&inputs, rules, project));
            let (symbol_findings, architecture_errors) = engine.run_symbols_cached(&inputs, &dependencies, &symbols, &files);
            findings.extend(symbol_findings);
            findings.extend(engine.run_duplicates_cached(&inputs, rules));
            (findings, architecture_errors)
        });
        cache.finish();
        let mut findings = RuleEngine::without_declared(findings, units, &frontends);
        findings.sort_by(finding_order);
        findings.dedup();
        let kept = self.in_scope(self.focused(ward_native_gates::application::target_version::for_target(excluded(findings, set), set, root, self.toolkit.targets.as_ref())));
        let errors = run.execution_errors().iter().cloned().chain(architecture_errors).collect();
        (RuleRunResult::new(kept, errors, run.not_run().to_vec()), FileCounts { analysed: cached.analyzed, from_cache: cached.cached })
    }

    /// The rules of the check's `layers`, `cycles` and `independence` tables, as 0.12.x builds them.
    fn architecture_rules(&self) -> Vec<RuleDefinition> {
        let settings = &self.settings;
        let rule = |id: &str, body: String| RuleDefinition::new(id, ENGINE_LANGUAGES, RuleCapability::Scopes, AnalysisSeverity::Error, body);
        let mut rules = Vec::new();
        if !settings.layers.is_empty() {
            log::debug!("event=architecture-boundaries count={}", settings.layers.len());
            rules.push(rule(LAYERS, architecture::layers_body(&settings.layers)));
        }
        if !settings.cycle_roots.is_empty() {
            rules.push(rule(CYCLES, settings.cycle_roots.join(",")));
        }
        if !settings.independence.is_empty() {
            rules.push(rule(INDEPENDENCE, architecture::tables_body(&settings.independence)));
        }
        rules.into_iter().filter_map(Result::ok).collect()
    }

    /// The native type facts of the project; those of Java also read the classes of the check's
    /// `java-classpath` file, which must be readable.
    fn type_facts(&self, root: &Path) -> Result<Vec<LanguageTypeFacts>, String> {
        let mut typed = Vec::new();
        for adapters in &self.toolkit.type_facts {
            match &self.settings.java_classpath {
                Some(file) => typed.extend(adapters.for_classpath(root, file).map_err(|error| format!("[checks.{}] {}", self.name, error.0))?),
                None => typed.extend(adapters.for_project(root)),
            }
        }
        Ok(typed)
    }

    /// The manifest files the project checks read; none without a manifest reader.
    fn project_files(&self, root: &Path) -> Result<ProjectFiles, WardError> {
        self.manifests.as_ref().map_or_else(|| Ok(ProjectFiles::empty()), |manifests| manifests.read(root, &self.toolkit.manifests()))
    }

    /// Keeps the findings in the edited files. Execution errors and rules that did not run stay, so
    /// unanalysed code is never a pass, even outside the edited files.
    /// The units without the minified scripts and the vendored files, which are left out before
    /// parsing; a file that `--path` names, or that an agent edited, is analysed all the same.
    fn without_skipped(&self, units: Vec<SourceUnit>, set: &RuleSet) -> (Vec<SourceUnit>, Vec<SkippedFile>) {
        let (mut kept, mut skipped) = (Vec::new(), Vec::new());
        for unit in units {
            match self.skip_reason(&unit, set) {
                Some(reason) => skipped.push(SkippedFile::new(unit.path(), reason)),
                None => kept.push(unit),
            }
        }
        for reason in [minified::MINIFIED, minified::VENDORED, minified::EXCLUDED] {
            let files = skipped.iter().filter(|file| file.reason == reason).count();
            if files > 0 {
                log::info!("event=source-skipped reason={reason} files={files}");
            }
        }
        (kept, skipped)
    }

    fn skip_reason(&self, unit: &SourceUnit, set: &RuleSet) -> Option<&'static str> {
        if self.named(unit.path()) {
            return None;
        }
        if set.global_excludes().excludes(unit.path()) {
            return Some(minified::EXCLUDED);
        }
        let name = unit.path().rsplit('/').next().unwrap_or_default();
        if is_script(unit.language()) && (minified::minified_name(name) || minified::minified_text(unit.text())) {
            Some(minified::MINIFIED)
        } else if minified::vendored_path(unit.path()) {
            Some(minified::VENDORED)
        } else if is_script(unit.language()) && minified::vendored_header(unit.text()) {
            log::debug!("event=vendored-skipped by=header path={}", unit.path());
            Some(minified::VENDORED)
        } else {
            None
        }
    }

    /// The units without the files over the size limit, which are never analysed: those nobody
    /// named are listed as skipped, and those `--path` names or an agent edited become analysis
    /// errors, so the gate cannot pass a file it did not look at. `too_large` holds the files the
    /// reader did not read; the units over the limit join them.
    fn without_oversized(&self, units: Vec<SourceUnit>, mut too_large: Vec<TooLarge>) -> (Vec<SourceUnit>, Vec<SkippedFile>, Vec<RuleExecutionError>) {
        let (large, kept): (Vec<SourceUnit>, Vec<SourceUnit>) = units.into_iter().partition(|unit| unit.text().len() as u64 > oversize::MAX_FILE_BYTES);
        too_large.extend(large.iter().map(|unit| TooLarge { path: unit.path().to_owned(), bytes: unit.text().len() as u64 }));
        too_large.sort_by(|left, right| left.path.cmp(&right.path));
        if !too_large.is_empty() {
            log::info!("event=source-skipped reason={} files={} limit={}", oversize::TOO_LARGE, too_large.len(), oversize::MAX_FILE_BYTES);
        }
        let (named, listed): (Vec<TooLarge>, Vec<TooLarge>) = too_large.into_iter().partition(|file| self.named(&file.path));
        let errors = named.iter().map(|file| RuleExecutionError { rule_id: None, path: Some(file.path.clone()), reason: format!("not analysed: {}", oversize::describe(file.bytes)) }).collect();
        (kept, listed.iter().map(|file| SkippedFile::too_large(&file.path, file.bytes)).collect(), errors)
    }

    /// The units without the files whose syntax tree is over the work limit (#1250), which are not
    /// analysed either: those nobody named are listed as skipped, and those `--path` names or an
    /// agent edited become analysis errors, as for the size limit.
    fn without_complex(&self, units: Vec<SourceUnit>, budget: oversize::SyntaxBudget, cache: &dyn AnalysisCache) -> (Vec<SourceUnit>, Vec<SkippedFile>, Vec<RuleExecutionError>) {
        let (mut kept, mut complex) = (Vec::new(), Vec::new());
        for unit in units {
            if self.over_budget(&unit, budget, cache) {
                complex.push(unit.path().to_owned());
            } else {
                kept.push(unit);
            }
        }
        if !complex.is_empty() {
            log::info!("event=source-skipped reason={} files={} limit={}", oversize::TOO_COMPLEX, complex.len(), budget.max_nodes);
        }
        let (named, listed): (Vec<_>, Vec<_>) = complex.into_iter().partition(|path| self.named(path));
        let errors = named.into_iter().map(|path| RuleExecutionError { rule_id: None, path: Some(path), reason: format!("not analysed: {}", oversize::describe_nodes(budget.max_nodes)) }).collect();
        (kept, listed.iter().map(|path| SkippedFile::too_complex(path, budget.max_nodes)).collect(), errors)
    }

    /// Whether the syntax tree of `unit` is over the budget. A file the frontend cannot parse is
    /// left to the analysis, which reports it. The frontend stops building at the limit, so a file
    /// over it is never held whole. The verdict is kept in `cache` under the text of the file: the
    /// node count of a file within the limit, or `>` and the limit it went over, so a warm run
    /// parses nothing here.
    fn over_budget(&self, unit: &SourceUnit, budget: oversize::SyntaxBudget, cache: &dyn AnalysisCache) -> bool {
        if (unit.text().len() as u64) < budget.measured_from_bytes {
            return false;
        }
        let key = format!("work-{}", sha256(&format!("{}\u{0}{:?}\u{0}{}", self.toolkit.version, unit.language(), unit.text())));
        if let Some(over) = cache.read(&key).and_then(|text| known_verdict(&text, budget.max_nodes)) {
            return over;
        }
        let Some(support) = self.toolkit.frontends.iter().find(|support| support.language() == unit.language()) else {
            return false;
        };
        let Some(count) = support.count_nodes(unit, budget.max_nodes) else {
            return false;
        };
        log::debug!("event=work-measured language={:?} bytes={} count={count:?}", unit.language(), unit.text().len());
        cache.write(&key, &match count {
            NodeCount::Within(nodes) => nodes.to_string(),
            NodeCount::Over => format!(">{}", budget.max_nodes),
        });
        count == NodeCount::Over
    }

    fn named(&self, path: &str) -> bool {
        self.focus.iter().chain(&self.settings.named).any(|named| named == path)
    }

    /// With `--scope production`, the findings in test files are left out.
    fn in_scope(&self, findings: Vec<AnalysisFinding>) -> Vec<AnalysisFinding> {
        if !self.settings.production_only {
            return findings;
        }
        findings.into_iter().filter(|finding| !finding.file().is_some_and(|file| Sources::Test.admits(file))).collect()
    }

    /// The run without the findings that a reviewed comment of the project suppresses, unless the
    /// check says `honor-suppressions = false`.
    fn honoring(&self, run: RuleRunResult, units: &[SourceUnit]) -> (RuleRunResult, Vec<suppressed::Suppressed>) {
        if !self.settings.honor_suppressions {
            return (run, Vec::new());
        }
        let (kept, suppressed) = suppressed::split(run.findings().to_vec(), units);
        (RuleRunResult::new(kept, run.execution_errors().to_vec(), run.not_run().to_vec()), suppressed)
    }

    fn focused(&self, findings: Vec<AnalysisFinding>) -> Vec<AnalysisFinding> {
        if self.focus.is_empty() {
            return findings;
        }
        let paths: BTreeSet<&str> = self.focus.iter().map(String::as_str).collect();
        findings.into_iter().filter(|finding| finding.file().is_some_and(|file| paths.contains(file))).collect()
    }
}

impl QualityGate for AnalysisGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        if !self.toolkit.catalog_errors.is_empty() {
            return results::configuration_error(&self.name, &self.toolkit.catalog_errors);
        }
        if !self.settings.unsupported.is_empty() {
            return unavailable(&self.name, &self.settings.unsupported);
        }
        let architecture = self.configurations.architecture(&project.root, self.settings.architecture_file.as_deref()).unwrap_or_default();
        let set = match self.rule_set(&project.root) {
            Ok(set) if architecture.problems.is_empty() => set,
            chosen => {
                let problems: Vec<String> = chosen.err().unwrap_or_default().into_iter().chain(architecture.problems).collect();
                return results::configuration_error(&self.name, &problems);
            }
        };
        let rules: Vec<RuleDefinition> = set.rules().iter().filter(|rule| rule.capability() != RuleCapability::Text && self.runs(rule)).cloned().collect();
        log::debug!("event=ward-gate rules={}", rules.len());
        let typed = match self.toolkit.engine.phase("type facts", || self.type_facts(&project.root)) {
            Ok(typed) => typed,
            Err(problem) => return results::configuration_error(&self.name, &[problem]),
        };
        let files = self.toolkit.engine.phase("discovery", || {
            let read = self.sources.read_files(&project.root, &self.toolkit.languages());
            read.and_then(|found| self.project_files(&project.root).map(|manifests| (found, manifests)))
        });
        match files {
            Ok((found, manifests)) => {
                let (units, mut skipped) = self.without_skipped(found.units, &set);
                let (units, oversized, unanalysed) = self.without_oversized(units, found.too_large);
                skipped.extend(oversized);
                let cache = self.toolkit.caches.open(&project.root, &self.settings.cache);
                let (units, complex, too_complex) = self.without_complex(units, oversize::SYNTAX_BUDGET, cache.as_ref());
                skipped.extend(complex);
                let unanalysed = unanalysed.into_iter().chain(too_complex).collect::<Vec<_>>();
                let (run, counts) = self.analyse(&project.root, (&units, &manifests), &rules, &set, (&architecture, &typed));
                let (run, suppressed) = self.honoring(results::with_errors(run, unanalysed), &units);
                let result = results::with_fail_on(results::result(&self.name, &run, &rules), self.settings.fail_on);
                let result = results::with_suppressed(result, &suppressed);
                results::with_files(result, counts, skipped)
            }
            Err(error) => GateResult { summary: Some(error.0.clone()), stderr: error.0, ..GateResult::new(&self.name, GateStatus::ExecutionError) },
        }
    }
}

/// One rule per family of the architecture file's rules (dependencies, naming, location), as
/// 0.12.x's `ArchitectureRun.definitions` builds them.
fn general_rules(architecture: &ArchitectureFile) -> Vec<RuleDefinition> {
    if !architecture.rules.is_empty() {
        log::debug!("event=architecture-rules file={} rules={}", architecture.name, architecture.rules.len());
    }
    [general::DEPENDENCIES, general::NAMING, general::LOCATION, general::UNIQUENESS]
        .into_iter()
        .filter_map(|id| {
            let own: Vec<ArchitectureRule> = architecture.rules.iter().filter(|rule| ConstraintKind::rule_id(rule.kind) == id).cloned().collect();
            (!own.is_empty()).then(|| RuleDefinition::new(id, ENGINE_LANGUAGES, RuleCapability::Scopes, AnalysisSeverity::Error, general::encode(&own)).ok())?
        })
        .collect()
}

/// The type facts of the languages that a rule of `rules` reads types of: the others get none, so
/// a project read for facts that no rule asks for costs nothing.
fn typed_by_rules(typed: &[LanguageTypeFacts], rules: &[RuleDefinition]) -> Vec<LanguageTypeFacts> {
    let asks = |language: AnalysisLanguage| rules.iter().any(|rule| rule.capability() == RuleCapability::Types && rule.languages().contains(&language));
    typed.iter().filter(|(language, _)| asks(*language)).cloned().collect()
}

/// The frontend with the native type facts of its language, when the project has some.
fn with_types(support: &FrontendSupport, typed: &[LanguageTypeFacts]) -> FrontendSupport {
    typed.iter().find(|(language, _)| *language == support.language()).map_or_else(|| support.clone(), |(_, facts)| support.clone().with_type_facts(Arc::clone(facts)))
}

/// The engine version joined with the project digest of each language, so a result is not reused
/// after the classes or names the project declares change.
fn project_version(engine: &str, frontends: &[FrontendSupport]) -> String {
    let digest: Vec<String> = frontends
        .iter()
        .map(|support| {
            let scopes = support.scopes().map(|scopes| scopes.project_digest()).unwrap_or_default();
            let facts = support.type_facts().map(|facts| facts.project_digest()).unwrap_or_default();
            scopes + &support.flow().map(|flow| flow.project_digest()).unwrap_or_default() + &facts
        })
        .collect();
    if digest.iter().all(String::is_empty) { engine.to_owned() } else { format!("{engine}+{}", sha256(&digest.join("|"))) }
}

const ENGINE_LANGUAGES: [AnalysisLanguage; 8] = [AnalysisLanguage::Java, AnalysisLanguage::Python, AnalysisLanguage::TypeScript, AnalysisLanguage::JavaScript, AnalysisLanguage::Swift, AnalysisLanguage::CSharp, AnalysisLanguage::Kotlin, AnalysisLanguage::Rust];

fn excluded(findings: Vec<AnalysisFinding>, set: &RuleSet) -> Vec<AnalysisFinding> {
    if set.exclude_paths().is_empty() {
        return findings;
    }
    let leaves_out = |finding: &AnalysisFinding| {
        finding.file().is_some_and(|file| {
            set.exclude_paths().iter().any(|(rule, patterns)| rule == finding.rule_id() && patterns.iter().any(|pattern| pattern.is_whole_match(file)))
        })
    };
    findings.into_iter().filter(|finding| !leaves_out(finding)).collect()
}

/// The problem of a check that lists rules in ward.toml while its rule file exists.
pub fn listed_with_file(check: &str, file: &str) -> String {
    format!("ward.toml: [checks.{check}] rules: the list is set in ward.toml and {file} exists; remove it and select rules in {file} under [select]")
}

fn unknown(check: &str, id: &str, catalog: &[RuleDefinition]) -> String {
    let known = if catalog.is_empty() {
        "No analysis rules are installed.".to_owned()
    } else {
        format!("Known rules: [{}].", catalog.iter().map(RuleDefinition::id).collect::<Vec<_>>().join(", "))
    };
    format!("Rule id '{id}' of check '{check}' is not a known analysis rule. {known}")
}

/// A check that sets a key the Rust build cannot honour must not run without it.
fn unavailable(name: &str, keys: &[String]) -> GateResult {
    let message = format!("Gate '{name}' (ward) sets {} which the Rust build does not support yet; the 0.12.x jar runs it.", keys.join(", "));
    GateResult { stderr: message.clone(), summary: Some(message), ..GateResult::new(name, GateStatus::Unavailable) }
}

/// The verdict a cache entry holds for the limit `max_nodes`: whether the file is over it, or none
/// when the entry does not tell (it went over a lower limit, or it is not an entry).
fn known_verdict(entry: &str, max_nodes: u64) -> Option<bool> {
    match entry.strip_prefix('>') {
        Some(went_over) => went_over.parse::<u64>().ok().filter(|limit| max_nodes <= *limit).map(|_| true),
        None => entry.parse::<u64>().ok().map(|nodes| nodes > max_nodes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::analysis::{ProjectManifests, RuleConfigurationFiles, SourceUnits};
    use ward_native_gates::domain::target_version::TargetVersions;
    use crate::domain::config::WardError;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;
    use std::sync::Arc;
    use crate::application::analysis::AnalysisCaches;
    use crate::domain::project_suppression::ProjectSuppression;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, FindingDetail};
    use ward_analysis_api::domain::ir::SyntaxNode;
    use ward_analysis_api::domain::ir::Span;
    use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};
    use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine};
    use ward_analysis_api::domain::port::TypeFacts;
    use ward_analysis_engine::application::selection::RuleConfigFile;
    use ward_analysis_engine::domain::check::ProjectCheck;
    use ward_analysis_engine::domain::rule::ProjectMatch;

    /// Parses every file into one leaf, which is all a project check needs here.
    struct OneLeaf;

    impl LanguageFrontend for OneLeaf {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span")), diagnostics: Vec::new() }
        }
    }

    struct Sources(Result<Vec<SourceUnit>, String>);

    impl SourceUnits for Sources {
        fn read(&self, _: &Path, _: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError> {
            self.0.clone().map_err(WardError)
        }
    }

    /// The manifests of a project: the names asked for are recorded, and the read fails with `Err`.
    struct Manifests(Result<ProjectFiles, String>, RefCell<Vec<BTreeSet<String>>>);

    impl ProjectManifests for Manifests {
        fn read(&self, _: &Path, names: &BTreeSet<String>) -> Result<ProjectFiles, WardError> {
            self.1.borrow_mut().push(names.clone());
            self.0.clone().map_err(WardError)
        }
    }

    /// Reports each manifest it is given at the first file.
    struct EachManifest;

    impl ProjectCheck for EachManifest {
        fn project(&self, _: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
            Vec::new()
        }

        fn project_with_files(&self, trees: &BTreeMap<String, SyntaxNode>, files: &ProjectFiles) -> Vec<ProjectMatch> {
            let first = trees.keys().next().cloned().unwrap_or_default();
            files.paths().map(|path| ProjectMatch { path: first.clone(), span: None, message: path.to_owned() }).collect()
        }
    }

    struct EachManifestProvider;

    impl CheckProvider for EachManifestProvider {
        fn name(&self) -> &str {
            "EachManifest"
        }

        fn checks(&self) -> BTreeMap<String, CheckFactory> {
            BTreeMap::from([("each-manifest".to_owned(), CheckFactory::new(|_| Ok(BuiltCheck::Project(Box::new(EachManifest)))))])
        }
    }

    struct NoTargets;

    impl TargetVersions for NoTargets {
        fn detect(&self, _: &Path, _: AnalysisLanguage, _: &str) -> Option<u32> {
            None
        }
    }

    struct NoCaches;

    impl AnalysisCaches for NoCaches {
        fn open(&self, _: &Path, _: &crate::domain::config::CacheSettings) -> Arc<dyn AnalysisCache> {
            struct Nothing;
            impl AnalysisCache for Nothing {
                fn read(&self, _: &str) -> Option<String> {
                    None
                }
                fn write(&self, _: &str, _: &str) {}
            }
            Arc::new(Nothing)
        }
    }

    struct Configuration(Option<(String, String)>);

    impl RuleConfigurationFiles for Configuration {
        fn read(&self, _: &Path, _: Option<&str>) -> Option<RuleConfigFile> {
            self.0.as_ref().map(|(name, text)| RuleConfigFile::parse(name, text))
        }
    }

    fn rule(id: &str) -> RuleDefinition {
        RuleDefinition::new(id, [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule")
    }

    fn toolkit(errors: &[&str]) -> Rc<RuleToolkit> {
        Rc::new(RuleToolkit {
            engine: RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(CheckRegistry::empty()))),
            frontends: Vec::<FrontendSupport>::new(),
            catalog: vec![rule("ward:python/a"), rule("ward:python/b")],
            catalog_errors: errors.iter().map(|e| (*e).to_owned()).collect(),
            dependencies: Vec::new(),
            type_facts: Vec::new(),
            caches: Box::new(NoCaches),
            version: "test".to_owned(),
            targets: Box::new(NoTargets),
        })
    }

    fn gate(settings: AnalysisSettings, errors: &[&str], units: Result<Vec<SourceUnit>, String>, file: Option<(&str, &str)>) -> GateResult {
        let configuration = file.map(|(name, text)| (name.to_owned(), text.to_owned()));
        let files = (Rc::new(Sources(units)) as Rc<dyn SourceUnits>, Rc::new(Configuration(configuration)) as Rc<dyn RuleConfigurationFiles>);
        let gate = AnalysisGate::new("ward", settings, &[], toolkit(errors), files);
        assert_eq!(gate.name(), "ward");
        gate.execute(&Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None))
    }

    fn settings(rules: &[&str], unsupported: &[&str]) -> AnalysisSettings {
        AnalysisSettings {
            rules: rules.iter().map(|r| (*r).to_owned()).collect(),
            rules_file: None,
            unsupported: unsupported.iter().map(|r| (*r).to_owned()).collect(),
            ..AnalysisSettings::default()
        }
    }

    #[test]
    fn rule_files_that_could_not_be_read_are_a_configuration_error() {
        let result = gate(settings(&[], &[]), &["broken.toml: bad"], Ok(Vec::new()), None);
        assert_eq!((result.status, result.stderr.as_str()), (GateStatus::ExecutionError, "broken.toml: bad"));
    }

    #[test]
    fn a_key_the_rust_build_cannot_honour_makes_the_gate_unavailable() {
        let result = gate(settings(&[], &["layers", "cycles"]), &[], Ok(Vec::new()), None);
        assert_eq!(result.status, GateStatus::Unavailable);
        assert!(result.stderr.contains("layers, cycles"), "{}", result.stderr);
    }

    #[test]
    fn a_rules_list_and_a_rules_file_together_are_a_problem() {
        let result = gate(settings(&["ward:python/a"], &[]), &[], Ok(Vec::new()), Some(("ward-rules.toml", "")));
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert!(result.stderr.contains("the list is set in ward.toml and ward-rules.toml exists"), "{}", result.stderr);
    }

    #[test]
    fn an_unknown_rule_id_names_the_known_ones() {
        let result = gate(settings(&["ward:python/zzz"], &[]), &[], Ok(Vec::new()), None);
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert!(result.stderr.contains("Rule id 'ward:python/zzz' of check 'ward' is not a known analysis rule. Known rules: [ward:python/a, ward:python/b]."), "{}", result.stderr);
        assert_eq!(unknown("c", "x", &[]), "Rule id 'x' of check 'c' is not a known analysis rule. No analysis rules are installed.");
    }

    #[test]
    fn a_rules_file_that_cannot_be_parsed_is_reported() {
        let result = gate(settings(&[], &[]), &[], Ok(Vec::new()), Some(("ward-rules.toml", "this is not toml")));
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert!(result.stderr.contains("ward-rules.toml"), "{}", result.stderr);
    }

    #[test]
    fn a_project_that_cannot_be_listed_is_an_execution_error() {
        let result = gate(settings(&[], &[]), &[], Err("cannot list".to_owned()), None);
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::ExecutionError, Some("cannot list")));
    }

    #[test]
    fn rules_without_a_frontend_are_not_run_and_never_pass() {
        let result = gate(settings(&["ward:python/a"], &[]), &[], Ok(Vec::new()), None);
        assert_eq!(result.status, GateStatus::Unavailable);
        assert_eq!(result.summary.as_deref(), Some("1 rule(s) not run, 0 file(s) analysed, 0 read from the cache"));
    }

    #[test]
    fn focus_keeps_only_the_findings_in_the_edited_files() {
        let finding = |file: &str| {
            let detail = FindingDetail { rule_id: "ward:python/a".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
            AnalysisFinding::new(detail, Some(file.to_owned()), Some((1, 1))).expect("finding")
        };
        let files = (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let focused = AnalysisGate::new("ward", settings(&[], &[]), &["a.py".to_owned()], toolkit(&[]), files);
        let kept = focused.focused(vec![finding("a.py"), finding("b.py")]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].file(), Some("a.py"));
    }

    fn skipped_of(focus: &[&str], units: &[(&str, AnalysisLanguage, String)]) -> (Vec<String>, Vec<SkippedFile>) {
        skipped_with("", focus, units)
    }

    /// As `skipped_of`, with the rule file `config` choosing the global `[exclude] paths` list.
    fn skipped_with(config: &str, focus: &[&str], units: &[(&str, AnalysisLanguage, String)]) -> (Vec<String>, Vec<SkippedFile>) {
        let set = RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", &format!("version = 1\n{config}")), &[], &[]);
        assert_eq!(set.problems(), Vec::<String>::new());
        let files = (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let focus: Vec<String> = focus.iter().map(|path| (*path).to_owned()).collect();
        let gate = AnalysisGate::new("ward", settings(&[], &[]), &focus, toolkit(&[]), files);
        let units = units.iter().map(|(path, language, text)| SourceUnit::new(*path, *language, text.as_str()).expect("unit")).collect();
        let (kept, skipped) = gate.without_skipped(units, &set);
        (kept.iter().map(|unit| unit.path().to_owned()).collect(), skipped)
    }

    fn bundle() -> String {
        (0..300).map(|i| format!("var a{i}=function(e,t){{return this.x(e,t)}};")).collect()
    }

    #[test]
    fn minified_scripts_are_left_out_by_name_or_by_their_long_code_lines_and_listed() {
        let script = "export function add(a, b) {\n  return a + b;\n}\n".to_owned();
        let data = format!("export const PIXELS = \"{}\";\nexport function size() {{\n  return PIXELS.length;\n}}\n", "QUJD".repeat(4_000));
        let units = [
            ("lib/vendor.min.js", AnalysisLanguage::JavaScript, script.clone()),
            ("dist/app.js", AnalysisLanguage::JavaScript, bundle()),
            ("src/pixels.ts", AnalysisLanguage::TypeScript, data),
            ("src/add.ts", AnalysisLanguage::TypeScript, script),
            ("tool.py", AnalysisLanguage::Python, bundle()),
        ];
        let (kept, skipped) = skipped_of(&[], &units);
        assert_eq!(kept, ["src/pixels.ts", "src/add.ts", "tool.py"]);
        assert_eq!(skipped, [SkippedFile::minified("lib/vendor.min.js"), SkippedFile::minified("dist/app.js")]);
    }

    #[test]
    fn the_findings_a_project_comment_suppresses_leave_the_run_unless_the_check_turns_it_off() {
        let detail = FindingDetail { rule_id: "ward:javascript/no-eval".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
        let finding = AnalysisFinding::new(detail, Some("a.js".to_owned()), Some((2, 1))).expect("finding");
        let unit = SourceUnit::new("a.js", AnalysisLanguage::JavaScript, "// eslint-disable-next-line no-eval -- reviewed\neval(1);\n").expect("unit");
        let files = || (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let run = || RuleRunResult::new(vec![finding.clone()], Vec::new(), Vec::new());
        let honoring = AnalysisSettings { honor_suppressions: true, ..settings(&[], &[]) };
        let (kept, suppressed) = AnalysisGate::new("ward", honoring, &[], toolkit(&[]), files()).honoring(run(), std::slice::from_ref(&unit));
        assert_eq!((kept.findings().len(), suppressed.len()), (0, 1));
        let (kept, suppressed) = AnalysisGate::new("ward", settings(&[], &[]), &[], toolkit(&[]), files()).honoring(run(), &[unit]);
        assert_eq!((kept.findings().len(), suppressed.len()), (1, 0));
        let listed = results::with_suppressed(GateResult::new("ward", GateStatus::Passed), &[(finding, ProjectSuppression { line: 2, rule: "no-eval".to_owned(), reason: Some("reviewed".to_owned()), directive: "eslint-disable-next-line" })]);
        assert_eq!((listed.suppressed.len(), listed.suppressed[0].reason.as_deref(), listed.suppressed[0].by.as_str()), (1, Some("reviewed"), "eslint-disable-next-line"));
    }

    #[test]
    fn a_python_noqa_is_listed_as_suppressed_and_reported_when_the_check_turns_honoring_off() {
        let detail = FindingDetail { rule_id: "ward:python/unused-import".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
        let finding = AnalysisFinding::new(detail, Some("a.py".to_owned()), Some((1, 8))).expect("finding");
        let unit = SourceUnit::new("a.py", AnalysisLanguage::Python, "import os  # noqa: F401\n").expect("unit");
        let files = || (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let run = || RuleRunResult::new(vec![finding.clone()], Vec::new(), Vec::new());
        let honoring = AnalysisSettings { honor_suppressions: true, ..settings(&[], &[]) };
        let (kept, suppressed) = AnalysisGate::new("ward", honoring, &[], toolkit(&[]), files()).honoring(run(), std::slice::from_ref(&unit));
        assert_eq!((kept.findings().len(), suppressed.len(), suppressed[0].1.directive), (0, 1, "noqa"));
        let (kept, suppressed) = AnalysisGate::new("ward", settings(&[], &[]), &[], toolkit(&[]), files()).honoring(run(), &[unit]);
        assert_eq!((kept.findings().len(), suppressed.len()), (1, 0));
    }

    #[test]
    fn a_script_that_opens_with_a_library_banner_is_vendored_and_one_with_its_own_header_is_not() {
        let banner = "/*! fooquery v1.2.3 | (c) Someone | MIT license */\nexport const a = 1;\n".to_owned();
        let own = "/* Copyright (c) Acme Corp. */\nexport const a = 1;\n".to_owned();
        let units = [
            ("src/lib.js", AnalysisLanguage::JavaScript, banner.clone()),
            ("src/own.js", AnalysisLanguage::JavaScript, own),
            ("src/lib.py", AnalysisLanguage::Python, banner),
        ];
        let (kept, skipped) = skipped_of(&[], &units);
        assert_eq!(kept, ["src/own.js", "src/lib.py"]);
        assert_eq!(skipped, [SkippedFile::new("src/lib.js", "vendored")]);
        assert_eq!(skipped_of(&["src/lib.js"], &units[..1]).1, Vec::new());
    }

    #[test]
    fn vendored_files_are_left_out_in_any_language_and_listed_unless_named() {
        let units = [
            ("vendor/lib.py", AnalysisLanguage::Python, "x = 1\n".to_owned()),
            ("a/third_party/b.ts", AnalysisLanguage::TypeScript, "export const a = 1;\n".to_owned()),
            ("src/vendor.py", AnalysisLanguage::Python, "x = 1\n".to_owned()),
        ];
        let (kept, skipped) = skipped_of(&[], &units);
        assert_eq!(kept, ["src/vendor.py"]);
        assert_eq!(skipped, [SkippedFile::new("vendor/lib.py", "vendored"), SkippedFile::new("a/third_party/b.ts", "vendored")]);
        let (kept, skipped) = skipped_of(&["vendor/lib.py"], &units[..1]);
        assert_eq!((kept, skipped), (vec!["vendor/lib.py".to_owned()], Vec::new()));
    }

    #[test]
    fn files_of_the_global_exclude_list_are_left_out_before_analysis_and_counted_as_excluded() {
        let source = |path: &'static str| (path, AnalysisLanguage::TypeScript, "export const a = 1;\n".to_owned());
        let units = [source("src/a.test.ts"), source("tests/deep/b.ts"), source("src/a.ts")];
        let config = "[exclude]\npaths = [\"**/*.test.ts\", \"tests/**\"]\n";
        let (kept, skipped) = skipped_with(config, &[], &units);
        assert_eq!(kept, ["src/a.ts"]);
        let excluded = |path: &str| SkippedFile::new(path, "excluded");
        assert_eq!(skipped, [excluded("src/a.test.ts"), excluded("tests/deep/b.ts")]);
        let counts = FileCounts { analysed: 1, from_cache: 0 };
        assert_eq!(counts.describe(&skipped), "1 file(s) analysed, 0 read from the cache, 2 skipped (2 excluded)");
        assert_eq!(skipped_with(config, &["src/a.test.ts"], &units[..1]).1, Vec::new());
    }

    #[test]
    fn scope_production_leaves_out_the_findings_in_test_files() {
        let finding = |file: &str| {
            let detail = FindingDetail { rule_id: "ward:python/a".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
            AnalysisFinding::new(detail, Some(file.to_owned()), Some((1, 1))).expect("finding")
        };
        let files = || (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let production = AnalysisSettings { production_only: true, ..settings(&[], &[]) };
        let all = vec![finding("src/a.py"), finding("tests/test_a.py")];
        let kept = AnalysisGate::new("ward", production, &[], toolkit(&[]), files()).in_scope(all.clone());
        assert_eq!(kept.iter().map(|f| f.file()).collect::<Vec<_>>(), [Some("src/a.py")]);
        assert_eq!(AnalysisGate::new("ward", settings(&[], &[]), &[], toolkit(&[]), files()).in_scope(all).len(), 2);
    }

    #[test]
    fn a_minified_script_that_path_names_is_analysed() {
        let (kept, skipped) = skipped_of(&["dist/app.js"], &[("dist/app.js", AnalysisLanguage::JavaScript, bundle())]);
        assert_eq!((kept, skipped), (vec!["dist/app.js".to_owned()], Vec::new()));
    }

    fn gate_with_focus(focus: &[&str]) -> AnalysisGate {
        let files = (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let focus: Vec<String> = focus.iter().map(|path| (*path).to_owned()).collect();
        AnalysisGate::new("ward", settings(&[], &[]), &focus, toolkit(&[]), files)
    }

    #[test]
    fn a_file_over_the_limit_that_nobody_named_is_listed_as_not_analysed() {
        let large = vec![TooLarge { path: "gen/Big.java".to_owned(), bytes: 9_000_000 }];
        let (kept, skipped, errors) = gate_with_focus(&[]).without_oversized(Vec::new(), large);
        assert_eq!(skipped, [SkippedFile::too_large("gen/Big.java", 9_000_000)]);
        assert!(kept.is_empty() && errors.is_empty());
    }

    #[test]
    fn a_file_over_the_limit_that_path_names_is_an_analysis_error_never_a_pass() {
        let large = vec![TooLarge { path: "gen/Big.java".to_owned(), bytes: 9_000_000 }, TooLarge { path: "gen/Other.java".to_owned(), bytes: 5_000_000 }];
        let (_, skipped, errors) = gate_with_focus(&["gen/Big.java"]).without_oversized(Vec::new(), large);
        assert_eq!(skipped, [SkippedFile::too_large("gen/Other.java", 5_000_000)]);
        assert_eq!(errors, [RuleExecutionError { rule_id: None, path: Some("gen/Big.java".to_owned()), reason: "not analysed: 9000000 bytes, over the limit of 1048576 bytes".to_owned() }]);
        let status = results::result("ward", &results::with_errors(RuleRunResult::default(), errors), &[]);
        assert_eq!(status.status, GateStatus::ExecutionError);
        assert!(status.stderr.contains("gen/Big.java") && status.stderr.contains("9000000 bytes"), "{}", status.stderr);
    }

    #[test]
    fn a_unit_over_the_limit_is_left_out_and_a_small_one_is_kept() {
        let big = format!("{}\n", "x = 1".repeat(oversize::MAX_FILE_BYTES as usize / 4));
        let units = vec![SourceUnit::new("big.py", AnalysisLanguage::Python, big.as_str()).expect("unit"), SourceUnit::new("small.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")];
        let (kept, skipped, _) = gate_with_focus(&[]).without_oversized(units, Vec::new());
        assert_eq!((kept.iter().map(|unit| unit.path()).collect::<Vec<_>>(), skipped.len()), (vec!["small.py"], 1));
        assert_eq!(skipped[0].path, "big.py");
    }

    /// A cache that keeps its entries in memory.
    #[derive(Default)]
    struct Memory(std::sync::Mutex<BTreeMap<String, String>>);

    impl AnalysisCache for Memory {
        fn read(&self, key: &str) -> Option<String> {
            self.0.lock().expect("lock").get(key).cloned()
        }
        fn write(&self, key: &str, value: &str) {
            self.0.lock().expect("lock").insert(key.to_owned(), value.to_owned());
        }
    }

    /// Parses a file into as many leaves as it has bytes, and counts the parses.
    struct OnePerByte(Arc<std::sync::atomic::AtomicUsize>);

    impl LanguageFrontend for OnePerByte {
        fn parse(&self, unit: &SourceUnit) -> ParseResult {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let leaf = SyntaxNode::leaf("x", Span::new(1, 1, 1, 1, 0, 0).expect("span"));
            ParseResult { tree: SyntaxNode { children: vec![leaf.clone(); unit.text().len()], ..leaf }, diagnostics: Vec::new() }
        }
    }

    fn dense_gate(focus: &[&str]) -> AnalysisGate {
        dense_gate_counting(focus, Arc::default())
    }

    fn dense_gate_counting(focus: &[&str], parses: Arc<std::sync::atomic::AtomicUsize>) -> AnalysisGate {
        let files = (Rc::new(Sources(Ok(Vec::new()))) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let focus: Vec<String> = focus.iter().map(|path| (*path).to_owned()).collect();
        let mut toolkit = Rc::try_unwrap(toolkit(&[])).ok().expect("one owner");
        toolkit.frontends = vec![FrontendSupport::new(AnalysisLanguage::Python, Arc::new(OnePerByte(parses)))];
        AnalysisGate::new("ward", settings(&[], &[]), &focus, Rc::new(toolkit), files)
    }

    fn two_files() -> Vec<SourceUnit> {
        let dense = "x".repeat(100);
        vec![SourceUnit::new("dense.py", AnalysisLanguage::Python, dense.as_str()).expect("unit"), SourceUnit::new("small.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")]
    }

    const SMALL: oversize::SyntaxBudget = oversize::SyntaxBudget { measured_from_bytes: 10, max_nodes: 50 };

    #[test]
    fn a_file_whose_tree_is_over_the_work_limit_is_listed_as_not_analysed() {
        let (kept, skipped, errors) = dense_gate(&[]).without_complex(two_files(), SMALL, &Memory::default());
        assert_eq!(kept.iter().map(|unit| unit.path()).collect::<Vec<_>>(), ["small.py"]);
        assert_eq!(skipped, [SkippedFile::too_complex("dense.py", 50)]);
        assert!(errors.is_empty());
    }

    #[test]
    fn a_second_run_over_the_same_files_measures_without_parsing_again() {
        let parses = Arc::new(std::sync::atomic::AtomicUsize::default());
        let gate = dense_gate_counting(&[], Arc::clone(&parses));
        let cache = Memory::default();
        let first = gate.without_complex(two_files(), SMALL, &cache);
        let after_first = parses.load(std::sync::atomic::Ordering::SeqCst);
        let second = gate.without_complex(two_files(), SMALL, &cache);
        assert_eq!(after_first, 1, "only the file over the measuring size is parsed");
        assert_eq!(parses.load(std::sync::atomic::Ordering::SeqCst), 1, "the warm run reads the count from the cache");
        assert_eq!((first.1, second.1.len()), (vec![SkippedFile::too_complex("dense.py", 50)], 1));
    }

    #[test]
    fn a_cache_entry_tells_the_verdict_for_the_limits_it_covers() {
        assert_eq!(known_verdict("40", 50), Some(false));
        assert_eq!(known_verdict("60", 50), Some(true));
        assert_eq!(known_verdict(">50", 50), Some(true), "a file over a limit is over the same limit");
        assert_eq!(known_verdict(">50", 20), Some(true), "and over a lower one");
        assert_eq!(known_verdict(">50", 80), None, "but a higher limit has to be measured again");
        assert_eq!(known_verdict("garbage", 50), None);
    }

    #[test]
    fn a_file_under_the_measuring_size_is_kept_without_a_parse() {
        let budget = oversize::SyntaxBudget { measured_from_bytes: 1_000, max_nodes: 0 };
        let (kept, skipped, _) = dense_gate(&[]).without_complex(two_files(), budget, &Memory::default());
        assert_eq!((kept.len(), skipped.len()), (2, 0));
    }

    #[test]
    fn a_file_over_the_work_limit_that_path_names_is_an_analysis_error_never_a_pass() {
        let (kept, skipped, errors) = dense_gate(&["dense.py"]).without_complex(two_files(), SMALL, &Memory::default());
        assert_eq!((kept.len(), skipped.len()), (1, 0));
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].path.as_deref(), Some("dense.py"));
        assert_eq!(errors[0].reason, "not analysed: over the limit of 50 syntax nodes");
        let status = results::result("ward", &results::with_errors(RuleRunResult::default(), errors), &[]);
        assert_eq!(status.status, GateStatus::ExecutionError);
    }

    fn manifest_gate(manifests: Rc<Manifests>) -> GateResult {
        let registry = CheckRegistry::new(vec![Box::new(EachManifestProvider)]).expect("registry");
        let frontend = Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>;
        let rule = RuleDefinition::new("ward:python/each", [AnalysisLanguage::Python], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"each-manifest\"").expect("rule");
        let toolkit = Rc::new(RuleToolkit {
            engine: RuleEngine::new(Arc::new(DeclarativeRuleMatcher::new(registry))),
            frontends: vec![FrontendSupport::new(AnalysisLanguage::Python, frontend).with_manifests(["package.json".to_owned()])],
            catalog: vec![rule],
            catalog_errors: Vec::new(),
            dependencies: Vec::new(),
            type_facts: Vec::new(),
            caches: Box::new(NoCaches),
            version: "test".to_owned(),
            targets: Box::new(NoTargets),
        });
        let units = Ok(vec![SourceUnit::new("a.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")]);
        let files = (Rc::new(Sources(units)) as Rc<dyn SourceUnits>, Rc::new(Configuration(None)) as Rc<dyn RuleConfigurationFiles>);
        let gate = AnalysisGate::new("ward", settings(&[], &[]), &[], toolkit, files).with_manifests(manifests);
        gate.execute(&Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None))
    }

    #[test]
    fn project_rules_read_the_manifests_their_frontends_name() {
        let texts = BTreeMap::from([("package.json".to_owned(), "{}".to_owned())]);
        let manifests = Rc::new(Manifests(Ok(ProjectFiles::new(texts)), RefCell::new(Vec::new())));
        let result = manifest_gate(Rc::clone(&manifests));
        assert_eq!(manifests.1.borrow().as_slice(), [BTreeSet::from(["package.json".to_owned()])]);
        assert_eq!(result.status, GateStatus::Failed, "{result:?}");
    }

    #[test]
    fn manifests_that_cannot_be_read_are_an_execution_error() {
        let manifests = Rc::new(Manifests(Err("cannot read package.json".to_owned()), RefCell::new(Vec::new())));
        let result = manifest_gate(manifests);
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::ExecutionError, Some("cannot read package.json")));
    }

    struct NoFacts;

    impl TypeFacts for NoFacts {
        fn facts_of(&self, _: &SourceUnit, _: &[Span], _: &BTreeSet<ward_analysis_api::domain::types::FactKind>) -> Arc<ward_analysis_api::domain::types::UnitTypeFacts> {
            Arc::default()
        }
    }

    #[test]
    fn only_a_language_with_native_type_facts_gets_them() {
        let frontend = Arc::new(OneLeaf) as Arc<dyn LanguageFrontend>;
        let typed: Vec<LanguageTypeFacts> = vec![(AnalysisLanguage::Python, Arc::new(NoFacts))];
        assert!(with_types(&FrontendSupport::new(AnalysisLanguage::Python, Arc::clone(&frontend)), &typed).type_facts().is_some());
        assert!(with_types(&FrontendSupport::new(AnalysisLanguage::Java, frontend), &typed).type_facts().is_none());
    }

    #[test]
    fn a_language_gets_its_type_facts_only_when_a_rule_reads_its_types() {
        let typed: Vec<LanguageTypeFacts> = vec![(AnalysisLanguage::CSharp, Arc::new(NoFacts)), (AnalysisLanguage::Python, Arc::new(NoFacts))];
        let rule = |capability, language| RuleDefinition::new(if language == AnalysisLanguage::CSharp { "ward:csharp/y" } else { "ward:python/y" }, [language], capability, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
        assert!(typed_by_rules(&typed, &[rule(RuleCapability::Syntax, AnalysisLanguage::CSharp)]).is_empty());
        let asked = typed_by_rules(&typed, &[rule(RuleCapability::Types, AnalysisLanguage::CSharp), rule(RuleCapability::Syntax, AnalysisLanguage::Python)]);
        assert_eq!(asked.iter().map(|(language, _)| *language).collect::<Vec<_>>(), vec![AnalysisLanguage::CSharp]);
    }
}
