//! Runs analysis rules over source units.
use super::cache::{self, CachedRun};
use super::collector::RuleRunCollector;
use super::frontend::FrontendSupport;
use super::prepared::{PreparedRule, Support, prepare_all};
use super::project::Sources;
use super::read_keys::Surface;
use super::partition::{Partition, reads_other_files};
use super::related::{ReadKeys, Related};
use super::file_entry::Store;
use super::symbols::outside_unchanged;
use super::stages::StageInputs;
use super::unit_run::Running;
#[cfg(any(test, feature = "verify-shared"))]
use super::related_reads::ReadWatch;
#[cfg(any(test, feature = "verify-shared"))]
use crate::domain::flow::taint::ProjectCalls;
use crate::domain::flow::taint::{ProjectShared, RoundStore};
#[cfg(any(test, feature = "verify-shared"))]
use crate::domain::rule::CompiledRule;
use crate::domain::rule::{ProjectFiles, RuleCapability, RuleDefinition, RuleExecutionError, RuleMatcher, RuleRunResult};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;
use ward_analysis_api::application::{sha256, sha256_bytes};
use ward_analysis_api::domain::ir::{AnalysisFinding, AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{
    AnalysisCache, DependencySupport, FileWork, TypeFacts, UntimedFileWork, WorkLimit, phase,
};

/// Runs rules only where the frontend of their language provides the capability. A unit or rule
/// that fails is recorded as an execution error and the run goes on. Findings come back sorted, so
/// the same input gives the same output, whatever the work limit.
#[derive(Clone)]
pub struct RuleEngine {
    matcher: Arc<dyn RuleMatcher>,
    limit: Arc<WorkLimit>,
    file_work: Arc<dyn FileWork>,
    dependencies: Arc<[DependencySupport]>,
    /// Verify mode: told each read of a related file.
    #[cfg(any(test, feature = "verify-shared"))]
    watch: Option<Arc<ReadWatch>>,
}

// Configuring the engine.
impl RuleEngine {
    /// An engine that builds its rules with `matcher` and analyses a unit at a time.
    #[must_use]
    pub fn new(matcher: Arc<dyn RuleMatcher>) -> Self {
        Self::with_limit(matcher, Arc::new(WorkLimit::serial()))
    }

    /// An engine that analyses as many units at once as `limit` allows.
    #[must_use]
    pub fn with_limit(matcher: Arc<dyn RuleMatcher>, limit: Arc<WorkLimit>) -> Self {
        Self {
            matcher,
            limit,
            file_work: Arc::new(UntimedFileWork),
            dependencies: Arc::from(Vec::new()),
            #[cfg(any(test, feature = "verify-shared"))]
            watch: None,
        }
    }

    /// The same engine, analysing as many units at once as `limit` allows.
    #[must_use]
    pub fn with_work_limit(mut self, limit: Arc<WorkLimit>) -> Self {
        self.limit = limit;
        self
    }

    /// The same engine, telling `file_work` the time of each rule on each unit.
    #[must_use]
    pub fn with_file_work(mut self, file_work: Arc<dyn FileWork>) -> Self {
        self.file_work = file_work;
        self
    }

    /// The same engine, giving the rules that read dependency bodies (taint) the graphs of the
    /// files each unit depends on, resolved by `dependencies`.
    #[must_use]
    pub fn with_dependencies(mut self, dependencies: Vec<DependencySupport>) -> Self {
        self.dependencies = Arc::from(dependencies);
        self
    }

    /// Verify mode: the same engine, telling `watch` each read that a check makes of a related
    /// file.
    #[cfg(any(test, feature = "verify-shared"))]
    #[must_use]
    pub fn watching_related_reads(mut self, watch: Arc<ReadWatch>) -> Self {
        self.watch = Some(watch);
        self
    }

    /// Runs `work` as the phase `name` of the run, timed like the files when the caller wants it.
    pub fn phase<T>(&self, name: &str, work: impl FnOnce() -> T) -> T {
        phase(self.file_work.as_ref(), name, work)
    }

    /// Where the time of the run is recorded.
    #[must_use]
    pub fn file_work(&self) -> Arc<dyn FileWork> {
        Arc::clone(&self.file_work)
    }

    /// What builds the rules.
    pub(super) fn matcher(&self) -> &dyn RuleMatcher {
        self.matcher.as_ref()
    }

    /// The dependency analyses of the languages.
    pub(super) fn dependencies(&self) -> &[DependencySupport] {
        &self.dependencies
    }

    /// The limit of the threads that analyse units.
    #[must_use]
    pub fn limit(&self) -> &Arc<WorkLimit> {
        &self.limit
    }
}

// Running the rules of the files, with and without the cache.
impl RuleEngine {
    /// Runs `rules` over `units`. A rule whose language has no frontend, or whose frontend lacks the
    /// rule's capability, is reported as not run.
    #[must_use]
    pub fn run(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        rules: &[RuleDefinition],
    ) -> RuleRunResult {
        log::debug!("event=run units={} rules={}", units.len(), rules.len());
        let support = by_language(frontends);
        let mut collector = RuleRunCollector::default();
        let prepared = prepare_all(rules, units, &support, self.matcher.as_ref(), &mut collector);
        let related = self.related(units, frontends, rules, None, None);
        self.prepare_project(&prepared, &related, None);
        self.file_work.begin(units.len());
        let running = Running { support: &support, prepared: &prepared, file_work: self.file_work.as_ref(), related: &related, #[cfg(any(test, feature = "verify-shared"))] watch: self.watch.as_deref() };
        let runs = phase(self.file_work.as_ref(), "rules", || {
            self.limit.map(units, |unit| {
                let started = Instant::now();
                let (run, _) = running.unit(unit);
                self.file_work.done(unit.path(), started, false);
                run
            })
        });
        runs.into_iter().for_each(|run| collector.add_all(run));
        collector.unread(&related.unparsed);
        let result = collector.result();
        let findings = Self::without_declared(result.findings().to_vec(), units, frontends);
        RuleRunResult::new(findings, result.execution_errors().to_vec(), result.not_run().to_vec())
    }

    /// `findings` without those that the units of their language declare hidden together (see
    /// `FindingSuppression::project`), such as a file a parent module declares as test code. A
    /// cached run leaves this to the caller, which applies it once over every finding it gathers.
    #[must_use]
    pub fn without_declared(
        findings: Vec<AnalysisFinding>,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
    ) -> Vec<AnalysisFinding> {
        let mut hides = Vec::new();
        let mut test_code = Vec::new();
        for support in frontends {
            let own: Vec<SourceUnit> = units
                .iter()
                .filter(|unit| unit.language() == support.language())
                .cloned()
                .collect();
            hides.push(support.suppression().project(&own));
            test_code.push(support.suppression().project_test_code(&own));
        }
        findings
            .into_iter()
            .filter(|finding| !hides.iter().any(|hidden| hidden(finding)))
            .map(|finding| {
                let marked = !finding.is_test_code() && test_code.iter().any(|is_test| is_test(&finding));
                if marked {
                    log::trace!("event=finding_marked_test_code rule={}", finding.rule_id());
                    finding.with_test_code(true)
                } else {
                    finding
                }
            })
            .collect()
    }

    /// Like [`Self::run`] (without [`Self::without_declared`]), reading each unit's outcome from
    /// the cache of `inputs` when neither the unit, the rules nor the version changed, and writing
    /// what it analyses. When the entry of the whole run lists a cached outcome for every unit, the
    /// run reads them and builds nothing else: no file is parsed for the taint preparation, the
    /// project summaries or the read surfaces (#1300).
    #[must_use]
    pub fn run_cached(&self, inputs: &StageInputs, rules: &[RuleDefinition]) -> CachedRun {
        let StageInputs { cache, version, release, extra, units, frontends } = *inputs;
        let support = by_language(frontends);
        let mut collector = RuleRunCollector::default();
        let prepared = phase(self.file_work.as_ref(), "prepare rules", || prepare_all(rules, units, &support, self.matcher.as_ref(), &mut collector));
        let rules_key = phase(self.file_work.as_ref(), "rules digest", || cache::rules_digest(rules));
        let digests: BTreeMap<&str, String> = phase(self.file_work.as_ref(), "type facts keys", || units.iter().map(|unit| (unit.path(), facts_digest(unit, &support, rules))).collect());
        let run_key = phase(self.file_work.as_ref(), "run key", || cache::run_key(version, &rules_key, extra, units, &digests));
        let mut unreported = Vec::new();
        let whole = phase(self.file_work.as_ref(), "whole run cache", || self.whole_run_from_cache(cache, &run_key, units));
        let outcomes = whole.unwrap_or_else(|| {
            let targets: Vec<&SourceUnit> = units.iter().collect();
            let run = UnitRun { units, targets: &targets, files: Read::All, frontends, rules, support: &support, prepared: &prepared };
            let AnalysedRun { outcomes, mut keys, related } = self.analysed_run(&run, Store { cache, release }, &rules_key, &digests);
            if !related.outside.record.is_empty() {
                keys.insert(cache::OUTSIDE, related.outside.record);
            }
            // What was made without a file whose frontend panicked is made again by the next run.
            if related.unparsed.is_empty() {
                cache.write(&run_key, &cache::encode_run(&keys));
            }
            unreported = related.unparsed;
            outcomes
        });
        let cached = outcomes.iter().filter(|(_, hit)| *hit).count();
        let analyzed = outcomes.len() - cached;
        log::debug!("event=cache-run analyzed={analyzed} cached={cached}");
        outcomes
            .into_iter()
            .for_each(|(run, _)| collector.add_all(run));
        collector.unread(&unreported);
        CachedRun {
            result: collector.result(),
            analyzed,
            cached,
            waiting: BTreeSet::new(),
        }
    }

    /// The cached outcome of every unit, when the entry of the run under `run_key` lists a key for
    /// each and every one of them is cached; none otherwise, and the run is analysed as usual.
    fn whole_run_from_cache(&self, cache: &dyn AnalysisCache, run_key: &str, units: &[SourceUnit]) -> Option<Vec<(RuleRunCollector, bool)>> {
        let entry = cache.read(run_key).filter(|text| cache::outside_record(text).is_none_or(|record| outside_unchanged(&self.dependencies, &record)));
        let keys = entry.and_then(|text| cache::decode_run(&text, units));
        let Some(keys) = keys.filter(|keys| keys.iter().all(|key| cache.contains(key))) else {
            log::debug!("event=run-entry outcome=miss");
            return None;
        };
        self.file_work.begin(units.len());
        let indexed: Vec<(&SourceUnit, &String)> = units.iter().zip(&keys).collect();
        let outcomes = phase(self.file_work.as_ref(), "rules", || self.limit.map(&indexed, |(unit, key)| {
            let started = Instant::now();
            let run = cache::read(cache, key);
            self.file_work.done(unit.path(), started, true);
            run.map(|run| (run, true))
        }));
        let outcomes: Option<Vec<_>> = outcomes.into_iter().collect();
        log::debug!("event=run-entry outcome={}", if outcomes.is_some() { "hit" } else { "unreadable" });
        outcomes
    }

    /// The outcome of each target of `run`, cached or analysed, and the key each is stored under. The key
    /// covers what the unit reads from the files it follows calls into, so a dependency whose read
    /// surface changed is analysed again; that surface is built from the stored entries of the files.
    pub(super) fn analysed_run<'a>(&self, run: &UnitRun<'a, '_>, store: Store, rules_key: &str, digests: &BTreeMap<&str, String>) -> AnalysedRun<'a> {
        let facts = typed_facts(run.support, run.rules, run.targets);
        // With one thread the facts load after the preparation, when the misses are known.
        let ahead = if self.limit.threads() > 1 { facts } else { Vec::new() };
        std::thread::scope(|scope| {
            let loading = (!ahead.is_empty()).then(|| scope.spawn(move || ahead.iter().for_each(|(_, facts, own)| facts.load_ahead(own))));
            let analysed = self.prepared_run(run, store, rules_key, digests);
            // Joined here so that a panic of the load is raised as it is; one of the run waits for the
            // load before it leaves the scope.
            if let Some(Err(payload)) = loading.map(std::thread::ScopedJoinHandle::join) {
                std::panic::resume_unwind(payload);
            }
            analysed
        })
    }

    /// [`Self::analysed_run`], while the type facts load what they are sure to need.
    fn prepared_run<'a>(&self, run: &UnitRun<'a, '_>, store: Store, rules_key: &str, digests: &BTreeMap<&str, String>) -> AnalysedRun<'a> {
        let cache = store.cache;
        let related = phase(self.file_work.as_ref(), "related files", || self.related(run.units, run.frontends, run.rules, Some(store), run.wanted().as_ref()));
        let rounds = Rounds { cache, release: store.release, write: matches!(run.files, Read::All) };
        phase(self.file_work.as_ref(), "prepare project", || self.prepare_project(run.prepared, &related, Some(rounds)));
        let reads = phase(self.file_work.as_ref(), "read keys", || self.read_keys(run.prepared, &related, &run.files_read(&related)));
        let keys: BTreeMap<&str, String> = phase(self.file_work.as_ref(), "unit keys", || {
            let versions = unit_versions(store.release, run.support);
            run.targets
                .iter()
                .map(|unit| {
                    let read = related.read_key(&reads, unit.path()) + digests.get(unit.path()).map_or("", String::as_str);
                    (unit.path(), cache::unit_key(versions.get(&unit.language()).map_or(store.release, String::as_str), rules_key, unit, &read))
                })
                .collect()
        });
        let missed = |unit: &SourceUnit| !cache::holds(cache, &keys[unit.path()], || related.trees_digest(unit.path()));
        phase(self.file_work.as_ref(), "prefetch facts", || prefetch_facts(&missed, run.support, run.rules, run.targets));
        self.file_work.begin(run.targets.len());
        let running = Running { support: run.support, prepared: run.prepared, file_work: self.file_work.as_ref(), related: &related, #[cfg(any(test, feature = "verify-shared"))] watch: self.watch.as_deref() };
        let outcomes = phase(self.file_work.as_ref(), "rules", || self.unit_outcomes(running, cache, run.targets, &keys));
        let (outcomes, stored): (Vec<_>, Vec<String>) = outcomes.into_iter().unzip();
        let keys = run.targets.iter().map(|unit| unit.path()).zip(stored).collect();
        AnalysedRun { outcomes, keys, related }
    }

    /// The read surface of each of `files`, after the project summaries, which it holds; none when
    /// no taint rule reads other files. The surface of a file left out is empty, so `files` must
    /// hold every file that a key asked for reads.
    fn read_keys(&self, prepared: &[PreparedRule], related: &Related, files: &[u32]) -> ReadKeys {
        if related.is_empty() {
            return ReadKeys::default();
        }
        phase(self.file_work.as_ref(), "taint read keys", || {
            let calls = related.calls();
            let mut surfaces: Vec<Surface> = (0..related.len()).map(|_| Surface::default()).collect();
            let computed = self.limit.map(files, |file| related.surface_of(*file as usize, &calls, prepared));
            files.iter().zip(computed).for_each(|(file, surface)| surfaces[*file as usize] = surface);
            related.read_keys(surfaces)
        })
    }
}

// The outcomes of the units of a cached run.
impl RuleEngine {
    /// The outcome of each of `targets`, with the flag that says the cache gave it and the key it
    /// is stored under: read under its key of `keys`, else analysed by `running` and written.
    fn unit_outcomes(&self, running: Running, cache: &dyn AnalysisCache, targets: &[&SourceUnit], keys: &BTreeMap<&str, String>) -> Vec<Outcome> {
        let found = self.limit.map(targets, |unit| {
            let started = Instant::now();
            let found = cache::cached_unit(cache, &keys[unit.path()], || running.related.trees_digest(unit.path()));
            found.map(|(run, at)| {
                self.file_work.done(unit.path(), started, true);
                ((run, true), at)
            })
        });
        let missed: Vec<&SourceUnit> = targets.iter().zip(&found).filter(|(_, found)| found.is_none()).map(|(unit, _)| *unit).collect();
        let store = |unit: &SourceUnit, started: Instant, analyse: &dyn Fn() -> (RuleRunCollector, bool)| {
            let (outcome, at) = cache::through_unit(cache, &keys[unit.path()], || running.related.trees_digest(unit.path()), analyse);
            self.file_work.done(unit.path(), started, outcome.1);
            (outcome, at)
        };
        // With fewer files than threads, the rules of each file share the threads.
        let analysed = if missed.len() < self.limit.threads() {
            let started = Instant::now();
            let ran = running.in_groups(&missed, &self.limit);
            missed.iter().zip(ran).map(|(unit, ran)| store(unit, started, &|| ran.clone())).collect()
        } else {
            self.limit.map(&missed, |unit| store(unit, Instant::now(), &|| running.unit(unit)))
        };
        let mut analysed = analysed.into_iter();
        found.into_iter().filter_map(|found| found.or_else(|| analysed.next())).collect()
    }
}

// Running the stages that read the whole project.
impl RuleEngine {
    /// Lets each taint rule read the graphs of every file of its languages before the units run,
    /// one rule per worker; the rules that read the same files share what no specification changes
    /// (see `ProjectShared`), which is dropped with the stage.
    fn prepare_project(&self, prepared: &[PreparedRule], related: &Related, rounds: Option<Rounds<'_>>) {
        let taint: Vec<&PreparedRule> = prepared
            .iter()
            .filter(|rule| rule.rule.as_ref().is_some_and(|rule| rule.definition().capability() == crate::domain::rule::RuleCapability::Taint))
            .collect();
        if taint.is_empty() || related.is_empty() {
            return;
        }
        phase(self.file_work.as_ref(), "taint summaries", || {
            let mut shared: BTreeMap<Vec<u32>, Arc<ProjectShared>> = BTreeMap::new();
            let rules: Vec<_> = taint
                .iter()
                .filter_map(|rule| {
                    let compiled = rule.rule.as_ref()?;
                    let files = related.files_in(&rule.runnable);
                    let parts = shared.entry(files).or_insert_with_key(|files| Arc::new(related.project_shared(files)));
                    Some((*rule, compiled, Arc::clone(parts)))
                })
                .collect();
            self.limit.map(&rules, |(rule, compiled, parts)| {
                let store = rounds.map(|rounds| rounds.of(compiled.definition(), &rule.runnable));
                compiled.prepare_project(parts, store.as_ref());
                #[cfg(any(test, feature = "verify-shared"))]
                verify_project(compiled.as_ref(), rule, related);
            })
        });
    }

    /// The graphs of the related files, read only when a rule of `rules` reads what other files
    /// hold: a taint rule, or a TypeScript or JavaScript rule that reads types, whose facts come
    /// from the files a unit imports.
    pub(super) fn related(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        rules: &[RuleDefinition],
        store: Option<Store>,
        wanted: Option<&BTreeSet<String>>,
    ) -> Related {
        if rules.iter().any(reads_other_files) {
            phase(self.file_work.as_ref(), "taint preparation", || {
                Related::build(units, frontends, (&self.dependencies, &Partition::of(&self.dependencies, rules)), &self.limit, store, wanted)
            })
        } else {
            Related::default()
        }
    }

    /// The findings and errors of a whole-project stage of the gate: those cached under what the
    /// stage reads, else `work`'s, which are written for the next run. `rule_sets` are the rules
    /// of each pass of the stage and `extra` digests whatever else it reads besides `units`; an
    /// edit to any file of `units` makes the stage run again. The flag says whether the cache
    /// supplied the outcome.
    pub fn cached_stage(
        &self,
        cache: &dyn AnalysisCache,
        stage: (&str, &str),
        rule_sets: &[&[RuleDefinition]],
        units: &[SourceUnit],
        extra: &str,
        work: impl FnOnce() -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>),
    ) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>, bool) {
        let collected = || {
            let (findings, errors) = work();
            RuleRunCollector { findings, errors, ..RuleRunCollector::default() }
        };
        self.kept_stage(cache, stage, (rule_sets, units, extra), collected)
    }

    /// [`Self::cached_stage`] for work that says whether what it gives may be kept.
    pub(super) fn kept_stage(
        &self,
        cache: &dyn AnalysisCache,
        stage: (&str, &str),
        (rule_sets, units, extra): (&[&[RuleDefinition]], &[SourceUnit], &str),
        work: impl FnOnce() -> RuleRunCollector,
    ) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>, bool) {
        let (version, name) = stage;
        let key = cache::stage_key(version, name, rule_sets, units, extra);
        let (run, hit) = cache::through(cache, &key, work);
        log::debug!("event=project-stage-cache stage={name} outcome={}", if hit { "hit" } else { "miss" });
        (run.findings, run.errors, hit)
    }

    /// The findings of the whole-project rules among `rules`, run once over all of `units`. A project
    /// rule is a fact about several files, so it runs after the per-unit rules.
    #[must_use]
    pub fn run_project(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        rules: &[RuleDefinition],
    ) -> Vec<AnalysisFinding> {
        self.run_project_with_files(units, frontends, rules, &ProjectFiles::empty())
    }

    /// Like [`Self::run_project`], handing every project check the manifest files of the project.
    #[must_use]
    pub fn run_project_with_files(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        rules: &[RuleDefinition],
        files: &ProjectFiles,
    ) -> Vec<AnalysisFinding> {
        self.project_rules(units, frontends, rules, files, None)
    }

    /// [`Self::run_project_with_files`], keeping in `store` (the cache and the engine version) the
    /// summaries of the checks that read them.
    pub(super) fn project_rules(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        rules: &[RuleDefinition],
        files: &ProjectFiles,
        store: Option<(&dyn AnalysisCache, &str)>,
    ) -> Vec<AnalysisFinding> {
        let support = by_language(frontends);
        let sources = Sources { units, support: &support, limit: &self.limit, store };
        super::project::run_project(self.matcher.as_ref(), &sources, rules, files)
    }

    /// The findings of the rules that read the summaries of the whole project (unused
    /// definitions and import cycles) among `rules`; `files` are the other files of the project,
    /// such as templates, by path.
    #[must_use]
    pub fn run_symbols(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        dependencies: &[DependencySupport],
        rules: &[RuleDefinition],
        files: &BTreeMap<String, String>,
    ) -> Vec<AnalysisFinding> {
        super::symbols::run(units, frontends, dependencies, rules, files).0
    }

    /// `run_symbols`, and why a general architecture rule of `ward-architecture.toml` cannot be
    /// evaluated (it selects no file, or a file it relates has no dependency edges).
    #[must_use]
    pub fn run_symbols_checked(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        dependencies: &[DependencySupport],
        rules: &[RuleDefinition],
        files: &BTreeMap<String, String>,
    ) -> (Vec<AnalysisFinding>, Vec<RuleExecutionError>) {
        super::symbols::run(units, frontends, dependencies, rules, files)
    }

    /// The findings of the duplicate-code rules among `rules`: each is compared over the tokens of
    /// every unit of its language, on this engine's work limit.
    #[must_use]
    pub fn run_duplicates(
        &self,
        units: &[SourceUnit],
        frontends: &[FrontendSupport],
        rules: &[RuleDefinition],
    ) -> Vec<AnalysisFinding> {
        super::duplicates::run(rules, units, frontends, &self.limit, None)
    }
}

/// Verify mode: panics, naming the rule and what differs, when the project-wide pass of `rule`
/// gives over the slim graphs what it does not give over the full ones.
#[cfg(any(test, feature = "verify-shared"))]
fn verify_project(compiled: &dyn CompiledRule, rule: &PreparedRule, related: &Related) {
    let id = compiled.definition().id();
    let full = related.full_graphs_in(&rule.runnable);
    assert!(ProjectCalls::of(related.graphs_in(&rule.runnable).iter()) == ProjectCalls::of(full.iter()), "the calls of the slim graphs differ from those of the full ones for rule {id}");
    compiled.assert_project_pass(&full);
}

/// Where the project-wide pass of the taint rules keeps its rounds in a cached run (see `RoundStore`): a full run
/// writes them, and a run of the edited files reads them.
#[derive(Clone, Copy)]
struct Rounds<'a> {
    cache: &'a dyn AnalysisCache,
    release: &'a str,
    write: bool,
}

impl<'a> Rounds<'a> {
    /// The store of the rule of `definition`, which reads the files of `languages` and those they reach.
    fn of(self, definition: &RuleDefinition, languages: &[AnalysisLanguage]) -> RoundStore<'a> {
        let mut read: Vec<String> = languages.iter().map(|language| format!("{language:?}")).collect();
        read.sort();
        let read = read.join(",");
        let rule = cache::digest(&[self.release, definition.id(), definition.body(), &read]);
        let group = cache::digest(&[self.release, &read]);
        RoundStore { cache: self.cache, digest_of: sha256_bytes, rule, group, write: self.write }
    }
}

/// The version in the keys of the units of each language: the engine and the project digest of that
/// language alone, so a declaration that its frontend does not read keeps their outcomes. What a
/// unit reads of a file of another language is in its read key, or in that digest (the Java and
/// Kotlin facts hold the classes of both, the TypeScript and JavaScript lowering the functions of
/// both). The keys of the whole run and of the whole-project stages hold every digest.
fn unit_versions(release: &str, support: &Support) -> BTreeMap<AnalysisLanguage, String> {
    let version = |digest: &str| if digest.is_empty() { release.to_owned() } else { format!("{release}+{}", sha256(digest)) };
    support.iter().map(|(language, frontend)| (*language, version(frontend.project_digest()))).collect()
}

/// What the type facts of `unit` read of other files, when a rule of the run reads type facts of
/// its language: a run of rules that read none keeps its key when another file changes.
pub(super) fn facts_digest(unit: &SourceUnit, support: &Support, rules: &[RuleDefinition]) -> String {
    let typed = rules.iter().any(|rule| rule.capability() == RuleCapability::Types && rule.languages().contains(&unit.language()));
    let facts = support.get(&unit.language()).and_then(FrontendSupport::type_facts);
    if typed { facts.map(|facts| facts.unit_digest(unit)).unwrap_or_default() } else { String::new() }
}

/// The type facts of a language, with the units it answers them for.
pub(super) type TypedFacts<'s, 'a> = (AnalysisLanguage, &'s dyn TypeFacts, Vec<&'a SourceUnit>);

/// The type facts that the rules of a run read, each with those of `units` in its language.
pub(super) fn typed_facts<'s, 'a>(support: &'s Support, rules: &[RuleDefinition], units: &[&'a SourceUnit]) -> Vec<TypedFacts<'s, 'a>> {
    let typed = |language: &AnalysisLanguage| rules.iter().any(|rule| rule.capability() == RuleCapability::Types && rule.languages().contains(language));
    let languages: BTreeSet<AnalysisLanguage> = units.iter().map(|unit| unit.language()).filter(typed).collect();
    let of = |language: &AnalysisLanguage| {
        let facts = support.get(language).and_then(FrontendSupport::type_facts)?;
        Some((*language, facts, units.iter().copied().filter(|unit| unit.language() == *language).collect()))
    };
    languages.iter().filter_map(of).collect()
}

/// When the cache has no outcome for some unit (`missed`), tells the type facts of the languages whose rules read
/// them to start the work every file shares, so it runs beside the rest of the run and not in the
/// worker of the first file that needs it. A run that is all cache hits starts nothing.
fn prefetch_facts(missed: &dyn Fn(&SourceUnit) -> bool, support: &Support, rules: &[RuleDefinition], units: &[&SourceUnit]) {
    let mut typed = typed_facts(support, rules, units);
    typed.iter_mut().for_each(|(.., own)| own.retain(|unit| missed(unit)));
    typed.retain(|(.., own)| !own.is_empty());
    if typed.is_empty() {
        return;
    }
    let languages: BTreeSet<AnalysisLanguage> = typed.iter().map(|(language, ..)| *language).collect();
    log::debug!("event=facts_prefetch languages={} missed={}", format_languages(&languages), typed.iter().map(|(.., own)| own.len()).sum::<usize>());
    for (_, facts, own) in typed {
        facts.prefetch_missed(&own);
    }
}

/// What a cached run analyses: the units, frontends and rules, the frontend of each language and
/// the prepared rules.
pub(super) struct UnitRun<'a, 'b> {
    /// Every unit, which the other files are read from.
    units: &'a [SourceUnit],
    /// The units whose outcomes are wanted, in the order of `units`.
    targets: &'b [&'a SourceUnit],
    files: Read,
    frontends: &'b [FrontendSupport],
    rules: &'b [RuleDefinition],
    support: &'b Support,
    prepared: &'b [PreparedRule],
}

/// The outcome of one unit, whether the cache gave it, and the key it is under.
type Outcome = ((RuleRunCollector, bool), String);

/// What a cached run gives for its targets, in order, the key each is stored under and the other
/// files as it read them.
pub(super) struct AnalysedRun<'a> {
    pub(super) outcomes: Vec<(RuleRunCollector, bool)>,
    pub(super) keys: BTreeMap<&'a str, String>,
    pub(super) related: Related,
}

/// The files whose read surfaces the keys of a run need.
#[derive(Clone, Copy)]
enum Read {
    All,
    /// Each target and the files it depends on.
    ByTargets,
}

impl<'a, 'b> UnitRun<'a, 'b> {
    /// The run of `targets`, some of `inputs.units`: only their keys are made.
    pub(super) fn of_targets(inputs: &StageInputs<'a>, targets: &'b [&'a SourceUnit], rules: &'b [RuleDefinition], support: &'b Support, prepared: &'b [PreparedRule]) -> Self
    where
        'a: 'b,
    {
        Self { units: inputs.units, targets, files: Read::ByTargets, frontends: inputs.frontends, rules, support, prepared }
    }

    /// The paths of the targets when only their keys are made.
    fn wanted(&self) -> Option<BTreeSet<String>> {
        match self.files {
            Read::All => None,
            Read::ByTargets => Some(self.targets.iter().map(|unit| unit.path().to_owned()).collect()),
        }
    }

    fn files_read(&self, related: &Related) -> Vec<u32> {
        match self.files {
            Read::All => (0..).take(related.len()).collect(),
            Read::ByTargets => related.read_by(self.targets.iter().map(|unit| unit.path())),
        }
    }
}

/// The languages as a comma-separated list, for a log event.
fn format_languages(languages: &BTreeSet<AnalysisLanguage>) -> String {
    languages.iter().map(|language| format!("{language:?}")).collect::<Vec<_>>().join(",")
}

pub(super) fn by_language(frontends: &[FrontendSupport]) -> Support {
    frontends
        .iter()
        .map(|support| (support.language(), support.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::sync::Mutex;
    use ward_analysis_api::domain::ir::{AnalysisSeverity, Span, SyntaxNode};
    use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult, TypeFacts};
    use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};

    struct OneLeaf;

    impl LanguageFrontend for OneLeaf {
        fn parse(&self, _: &SourceUnit) -> ParseResult {
            ParseResult { tree: SyntaxNode::leaf("x", Span::new(1, 1, 1, 2, 0, 1).expect("span")), diagnostics: Vec::new() }
        }
    }

    /// Records the paths of the units it was told to prefetch.
    struct Recording(Arc<Mutex<Vec<String>>>);

    impl TypeFacts for Recording {
        fn facts_in(&self, _: &SourceUnit, _: Option<&SyntaxNode>, _: &[Span], _: &BTreeSet<FactKind>) -> Arc<UnitTypeFacts> {
            Arc::default()
        }

        fn prefetch_missed(&self, missed: &[&SourceUnit]) {
            self.0.lock().expect("lock").extend(missed.iter().map(|unit| unit.path().to_owned()));
        }
    }

    fn support(language: AnalysisLanguage, seen: &Arc<Mutex<Vec<String>>>) -> FrontendSupport {
        FrontendSupport::new(language, Arc::new(OneLeaf)).with_type_facts(Arc::new(Recording(Arc::clone(seen))))
    }

    fn typed_rule(language: AnalysisLanguage, id: &str) -> RuleDefinition {
        RuleDefinition::new(id, [language], RuleCapability::Types, AnalysisSeverity::Error, "check = \"x\"").expect("rule")
    }

    fn prefetched(rules: &[RuleDefinition]) -> Vec<String> {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let frontends = [support(AnalysisLanguage::CSharp, &seen), support(AnalysisLanguage::JavaScript, &seen)];
        let units = [
            SourceUnit::new("a.cs", AnalysisLanguage::CSharp, "class A {}").expect("unit"),
            SourceUnit::new("b.js", AnalysisLanguage::JavaScript, "let b;").expect("unit"),
        ];
        prefetch_facts(&|_| true, &by_language(&frontends), rules, &units.iter().collect::<Vec<_>>());
        seen.lock().expect("lock").to_vec()
    }

    #[test]
    fn only_the_languages_whose_rules_read_type_facts_are_prefetched() {
        assert_eq!(prefetched(&[typed_rule(AnalysisLanguage::CSharp, "ward:csharp/t")]), ["a.cs"]);
    }

    #[test]
    fn nothing_is_prefetched_when_no_rule_reads_type_facts() {
        let syntax = RuleDefinition::new("ward:csharp/s", [AnalysisLanguage::CSharp], RuleCapability::Syntax, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
        assert!(prefetched(&[syntax]).is_empty());
    }

    /// Whether the related files are read for a rule of `language` and `capability`.
    fn reads_related(language: AnalysisLanguage, capability: RuleCapability) -> bool {
        use crate::application::rule::related::tests::{DeclaresItsFile, Edges, OneLeaf};
        let dependencies = vec![DependencySupport { language, summarizer: Arc::new(DeclaresItsFile), resolver: Arc::new(Edges(Vec::new())) }];
        let engine = RuleEngine::new(Arc::new(NoRules)).with_dependencies(dependencies);
        let units = [SourceUnit::new("a", language, "x").expect("unit")];
        let id = format!("ward:{}/r", format!("{language:?}").to_lowercase());
        let rule = RuleDefinition::new(&id, [language], capability, AnalysisSeverity::Error, "check = \"x\"").expect("rule");
        engine.related(&units, &[FrontendSupport::new(language, Arc::new(OneLeaf))], &[rule], None, None).len() == units.len()
    }

    use crate::domain::rule::CompiledRule;
    use ward_analysis_api::domain::port::AnalysisFailed;

    struct NoRules;

    impl RuleMatcher for NoRules {
        fn compile(&self, _: &RuleDefinition) -> Result<Box<dyn CompiledRule>, AnalysisFailed> {
            Err(AnalysisFailed::new("none"))
        }
    }

    #[test]
    fn other_files_are_read_for_taint_rules_and_for_typed_typescript_and_javascript_rules() {
        assert!(reads_related(AnalysisLanguage::TypeScript, RuleCapability::Types));
        assert!(reads_related(AnalysisLanguage::JavaScript, RuleCapability::Types));
        assert!(reads_related(AnalysisLanguage::Java, RuleCapability::Taint));
        assert!(!reads_related(AnalysisLanguage::CSharp, RuleCapability::Types));
        assert!(!reads_related(AnalysisLanguage::TypeScript, RuleCapability::Syntax));
    }

    #[test]
    fn the_languages_of_the_event_are_listed_in_order() {
        let languages = BTreeSet::from([AnalysisLanguage::JavaScript, AnalysisLanguage::CSharp]);
        let text = format_languages(&languages);
        assert!(text.contains("CSharp") && text.contains("JavaScript"), "{text}");
    }
}
