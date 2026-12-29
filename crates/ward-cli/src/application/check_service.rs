//! The `check` use case: detect the project, select the gates, run them and report.

use crate::application::member_checks;
use crate::application::gates::{GateFactory, GatePreflight, SkippedQualityGate, TypedQualityGate};
use crate::application::run_mode::RunMode;
use crate::application::runner::{self, CheckProgress};
use crate::application::selection;
use crate::domain::config::{CacheSettings, ConfigurationReader, GateConfiguration, WardConfiguration, WardError, EDIT_PROFILE, FILE_NAME};
use crate::domain::finding::RuleCount;
use crate::domain::gate::{CheckReport, GateResult, GateScope, QualityGate};
use crate::domain::partial::{Focus, GatePlan, PartialCheckPlan, PartialRun, PathExistence, Scope};
use crate::domain::paths;
use crate::domain::project::{Project, ProjectDiscovery, ProjectInspection, TaskRunner};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// What a caller chooses for one run.
#[derive(Debug, Clone, Default)]
pub struct CheckRunOptions {
    pub profiles: Vec<String>,
    pub fail_fast: bool,
    pub gates: Vec<String>,
    /// `--max-findings`; without it `max-findings` of `ward.toml` decides.
    pub max_findings: Option<usize>,
    /// `--rule`: list only the findings of these rule ids (and their counts); none lists all.
    pub rules: Vec<String>,
    /// `--offline`: no network request.
    pub offline: bool,
    /// The files an agent edited: analysed even when they look minified, as `--path` names them.
    pub named: Vec<PathBuf>,
    /// `--scope production`: the `ward` gate leaves the findings in test files out, and fails
    /// only on the rest.
    pub production_only: bool,
    /// The `[cache]` table of the repository's `ward.toml`, which its members use too; none reads it
    /// from the project the run is in.
    pub cache: Option<CacheSettings>,
}

/// `selected` with the cache settings of the run in every check: the repository's own when a member
/// is checked, else those of the file `selected` was read from.
fn cached(mut selected: WardConfiguration, options: &CheckRunOptions) -> WardConfiguration {
    if let Some(cache) = &options.cache {
        selected.cache = cache.clone();
    }
    let cache = selected.cache.clone();
    selected.checks.iter_mut().for_each(|check| check.analysis.cache = cache.clone());
    selected
}

/// `selected` with `files` named in every check, relative to `root`.
fn naming(selected: WardConfiguration, root: &Path, files: &[PathBuf], production_only: bool) -> WardConfiguration {
    if files.is_empty() && !production_only {
        return selected;
    }
    let named: Vec<String> = files.iter().map(|file| paths::reported(root, &paths::normalize(file))).collect();
    let checks = selected.checks.into_iter().map(|mut check| {
        check.analysis.named.extend(named.iter().cloned());
        check.analysis.production_only = production_only;
        check
    });
    WardConfiguration { checks: checks.collect(), ..selected }
}

/// Caps the findings each gate lists; 0 lists all.
fn limited(results: Vec<GateResult>, limit: usize, rules: &[String]) -> Vec<GateResult> {
    log::debug!("event=report-limit limit={limit} rules={}", rules.len());
    let keep = |count: &RuleCount| rules.is_empty() || rules.contains(&count.rule);
    results
        .into_iter()
        .map(|result| GateResult {
            findings: result.findings.clone().only_rules(rules).with_limit(limit),
            rules: result.rules.iter().filter(|count| keep(count)).cloned().collect(),
            ..result
        })
        .collect()
}

/// The check of the whole project, or the partial check of edited paths.
#[derive(Clone, Copy)]
enum RunKind {
    Full,
    Partial,
}

const NOT_AFFECTED: &str = "Not affected by the edited files";

pub struct CheckService {
    inspection: Box<dyn ProjectInspection>,
    reader: Box<dyn ConfigurationReader>,
    factory: GateFactory,
    existence: Box<dyn PathExistence>,
    mode: Rc<RunMode>,
    preflight: Option<Box<dyn GatePreflight>>,
    members: Option<Rc<dyn ProjectDiscovery>>,
    /// The build and type configuration that the `ward` analysis reads, by file name.
    configuration_files: BTreeSet<String>,
}

/// Construction and the optional collaborators of the service.
impl CheckService {
    pub fn new(
        inspection: Box<dyn ProjectInspection>,
        reader: Box<dyn ConfigurationReader>,
        factory: GateFactory,
        existence: Box<dyn PathExistence>,
    ) -> CheckService {
        CheckService { inspection, reader, factory, existence, mode: Rc::new(RunMode::default()), preflight: None, members: None, configuration_files: BTreeSet::new() }
    }

    /// Checks the enabled gates against the project before any of them is created.
    pub fn with_preflight(mut self, preflight: Box<dyn GatePreflight>) -> CheckService {
        self.preflight = Some(preflight);
        self
    }

    /// Finds the own-language members of a Turborepo root, which are checked as projects of their own.
    pub fn with_members(mut self, discovery: Rc<dyn ProjectDiscovery>) -> CheckService {
        self.members = Some(discovery);
        self
    }

    /// The files whose edit runs the whole `ward` check after it, besides Ward's own.
    pub fn with_configuration_files(mut self, names: BTreeSet<String>) -> CheckService {
        self.configuration_files = names;
        self
    }

    /// Shares the mode that the gates read with the service, which sets it from the options.
    pub fn with_run_mode(mut self, mode: Rc<RunMode>) -> CheckService {
        self.mode = mode;
        self
    }
}

/// The check of the whole project and of the members of a Turborepo root.
impl CheckService {
    /// The directories of the own-language members of `project`, none unless it is a Turborepo root.
    fn member_directories(&self, project: &Project) -> Vec<PathBuf> {
        match &self.members {
            Some(discovery) if project.task_runner == TaskRunner::Turbo => discovery.own_language_members(&project.root).into_iter().map(|member| member.root).collect(),
            _ => Vec::new(),
        }
    }

    /// Runs `run` in a member with the named gates it defines; a member that defines none of them
    /// is skipped, because only the root must know the name.
    fn member_options(&self, directory: &Path, options: &CheckRunOptions) -> Result<Option<CheckRunOptions>, WardError> {
        if options.gates.is_empty() {
            return Ok(Some(options.clone()));
        }
        let project = self.detect(directory)?;
        let defined = self.reader.read(&project.root.join(FILE_NAME))?;
        let own: Vec<String> = options.gates.iter().filter(|gate| defined.checks.iter().any(|check| &check.name == *gate)).cloned().collect();
        Ok((!own.is_empty()).then(|| CheckRunOptions { gates: own, ..options.clone() }))
    }

    fn verify<'a>(&self, project: &Project, checks: impl Iterator<Item = &'a GateConfiguration>) -> Result<(), WardError> {
        let Some(preflight) = &self.preflight else {
            return Ok(());
        };
        checks.filter(|check| check.enabled).try_for_each(|check| preflight.verify(check, project))
    }

    /// The project that contains `start`.
    pub fn find_project(&self, start: &Path) -> Option<Project> {
        self.inspection.detect(start)
    }

    /// Runs the gates the options select. The `edit` profile runs as a partial check without paths.
    pub fn check(&self, start: &Path, options: &CheckRunOptions, progress: &mut dyn CheckProgress) -> Result<CheckReport, WardError> {
        self.mode.use_offline(options.offline);
        if options.profiles.iter().any(|profile| profile == EDIT_PROFILE) {
            return self.check_partial(start, &[], options, progress);
        }
        let project = self.detect(start)?;
        let options = &self.with_repository_cache(&project, options);
        let directories = self.member_directories(&project);
        self.require_configurations(&project, Some(&project), &directories.iter().collect::<Vec<_>>(), options, RunKind::Full)?;
        let own = self.check_own(&project, options, progress)?;
        let mut nested = Vec::new();
        for directory in directories {
            if options.fail_fast && !member_checks::passed(&own, &nested) {
                break;
            }
            let report = match self.member_options(&directory, options)? {
                Some(named) => self.check(&directory, &named, progress)?,
                None => CheckReport::new(self.detect(&directory)?, Vec::new()),
            };
            nested.push(report);
        }
        Ok(member_checks::merge(own, nested))
    }

    /// `options` with the `[cache]` table of the repository the run started in, so that its
    /// members, which read their own `ward.toml`, use the same cache folder.
    fn with_repository_cache(&self, project: &Project, options: &CheckRunOptions) -> CheckRunOptions {
        let cache = options.cache.clone().or_else(|| self.reader.read(&project.root.join(FILE_NAME)).ok().map(|read| read.cache));
        CheckRunOptions { cache, ..options.clone() }
    }

    fn check_own(&self, project: &Project, options: &CheckRunOptions, progress: &mut dyn CheckProgress) -> Result<CheckReport, WardError> {
        let Some(selected) = selection::select(self.reader.as_ref(), &project.root, &options.profiles, &options.gates)? else {
            return Ok(CheckReport::new(project.clone(), Vec::new()));
        };
        let selected = cached(naming(selected, &project.root, &options.named, options.production_only), options);
        self.verify(project, selected.checks.iter())?;
        let gates = self.factory.create(&selected, &[]);
        let results = runner::run(project, &gates, options.fail_fast, progress);
        Ok(CheckReport::new(project.clone(), limited(results, options.max_findings.unwrap_or(selected.max_findings), &options.rules)))
    }
}

/// What a Turborepo run checks before any gate: the configuration of the root and of its members.
impl CheckService {
    /// Fails before any gate runs when the run of `root` or of one of the `members` it checks
    /// would fail for its configuration. The root's errors come first; `root` is none when it does
    /// not run.
    fn require_configurations(&self, project: &Project, root: Option<&Project>, members: &[&PathBuf], options: &CheckRunOptions, kind: RunKind) -> Result<(), WardError> {
        if members.is_empty() {
            return Ok(());
        }
        if let Some(root) = root {
            self.require_selection(root, options, kind)?;
        }
        members.iter().try_for_each(|member| self.require_member(project, member, options, kind))
    }

    fn require_member(&self, project: &Project, directory: &Path, options: &CheckRunOptions, kind: RunKind) -> Result<(), WardError> {
        let member = paths::reported(&project.root, directory);
        let file = directory.join(FILE_NAME);
        if !self.existence.exists(&file) {
            return Err(WardError::new(format!(
                "Turborepo member {member} has no {FILE_NAME}. Run 'ward init' in {member}, then run the check again."
            )));
        }
        self.require_member_selection(directory, options, kind).map_err(|error| {
            if error.0.contains(&file.display().to_string()) {
                return error;
            }
            WardError::new(format!("Turborepo member {member}: {}", error.0))
        })
    }

    fn require_member_selection(&self, directory: &Path, options: &CheckRunOptions, kind: RunKind) -> Result<(), WardError> {
        match self.member_options(directory, options)? {
            Some(named) => self.require_selection(&self.detect(directory)?, &named, kind),
            None => Ok(()),
        }
    }

    /// Selects the checks as the run of `project` does, without running any. A full run also
    /// verifies them; a partial run verifies only those its paths do not skip, when it runs.
    fn require_selection(&self, project: &Project, options: &CheckRunOptions, kind: RunKind) -> Result<(), WardError> {
        let profiles = match kind {
            RunKind::Full => options.profiles.clone(),
            RunKind::Partial => partial_profiles(options),
        };
        let selected = selection::select(self.reader.as_ref(), &project.root, &profiles, &options.gates)?;
        match (kind, selected) {
            (RunKind::Full, Some(selected)) => self.verify(project, selected.checks.iter()),
            _ => Ok(()),
        }
    }
}

/// The partial check of the edited paths.
impl CheckService {
    /// Runs the selected gates for the edited `paths`, by default the `edit` profile. A check with
    /// a `paths` table is skipped, narrowed to the paths or run in full, as the plan decides; the
    /// plan also decides for a `ward` check by the profiles of the run (see [`PartialRun`]).
    pub fn check_partial(
        &self,
        start: &Path,
        paths: &[PathBuf],
        options: &CheckRunOptions,
        progress: &mut dyn CheckProgress,
    ) -> Result<CheckReport, WardError> {
        self.mode.use_offline(options.offline);
        let project = self.detect(start)?;
        let options = &self.with_repository_cache(&project, options);
        let directories = self.member_directories(&project);
        if directories.is_empty() {
            return self.partial_of(&project, paths, options, progress);
        }
        let root_paths: Vec<PathBuf> = paths.iter().filter(|path| !member_checks::inside_any(path, &directories)).cloned().collect();
        let edited = |directory: &&PathBuf| paths.is_empty() || paths.iter().any(|path| member_checks::inside(path, directory));
        let root_runs = paths.is_empty() || !root_paths.is_empty();
        let root = root_runs.then_some(&project);
        self.require_configurations(&project, root, &directories.iter().filter(edited).collect::<Vec<_>>(), options, RunKind::Partial)?;
        let own = if root_runs {
            self.partial_of(&project, &root_paths, options, progress)?
        } else {
            CheckReport::new(project.clone(), Vec::new())
        };
        let mut nested = Vec::new();
        for directory in &directories {
            let member_paths: Vec<PathBuf> = paths.iter().filter(|path| member_checks::inside(path, directory)).cloned().collect();
            if !paths.is_empty() && member_paths.is_empty() {
                continue;
            }
            let report = match self.member_options(directory, options)? {
                Some(named) => self.check_partial(directory, &member_paths, &named, progress)?,
                None => CheckReport::new(self.detect(directory)?, Vec::new()),
            };
            nested.push(report);
        }
        Ok(member_checks::merge(own, nested))
    }

    fn partial_of(&self, project: &Project, paths: &[PathBuf], options: &CheckRunOptions, progress: &mut dyn CheckProgress) -> Result<CheckReport, WardError> {
        let project = project.clone();
        let profiles = partial_profiles(options);
        let Some(selected) = selection::select(self.reader.as_ref(), &project.root, &profiles, &options.gates)? else {
            return Ok(CheckReport::new(project, Vec::new()));
        };
        let plan = if paths.is_empty() {
            PartialCheckPlan::without_paths(&selected.checks)
        } else {
            PartialCheckPlan::create(&project.root, &selected.checks, paths, self.existence.as_ref(), self.partial_run(&profiles))
        };
        let named: Vec<PathBuf> = paths.iter().chain(&options.named).cloned().collect();
        let selected = cached(naming(selected, &project.root, &named, options.production_only), options);
        self.verify(&project, selected.checks.iter().filter(|check| !skipped(check, &plan)))?;
        let gates = self.partial_gates(&selected, &plan);
        let results = runner::run(&project, &gates, options.fail_fast, progress);
        let results = limited(results, options.max_findings.unwrap_or(selected.max_findings), &options.rules);
        Ok(scoped(CheckReport::new(project, results), &plan, paths))
    }

    fn partial_run(&self, profiles: &[String]) -> PartialRun<'_> {
        if profiles.iter().all(|profile| profile == EDIT_PROFILE) {
            PartialRun::AfterEdit { configuration_files: &self.configuration_files }
        } else {
            PartialRun::Profiles
        }
    }

    fn detect(&self, start: &Path) -> Result<Project, WardError> {
        self.inspection
            .detect(start)
            .ok_or_else(|| WardError::new(format!("No supported project detected in {}.", start.display())))
    }

    /// The selected gates in order: a gate the plan skips runs nothing, a narrowed one runs its
    /// command followed by the plan's arguments.
    fn partial_gates(&self, selected: &WardConfiguration, plan: &PartialCheckPlan) -> Vec<Box<dyn QualityGate>> {
        let executed = WardConfiguration {
            checks: selected.checks.iter().filter(|check| !skipped(check, plan)).map(|check| narrowed(check, plan)).collect(),
            max_findings: selected.max_findings,
            cache: selected.cache.clone(),
        };
        let focus: Vec<(String, Focus)> =
            plan.gates.iter().filter(|gate| gate.focus != Focus::Project).map(|gate| (gate.gate.clone(), gate.focus.clone())).collect();
        let mut created = self.factory.create(&executed, &focus).into_iter();
        let mut gates: Vec<Box<dyn QualityGate>> = Vec::with_capacity(selected.checks.len());
        for check in &selected.checks {
            if skipped(check, plan) {
                let gate = SkippedQualityGate::new(&check.name, NOT_AFFECTED);
                gates.push(Box::new(TypedQualityGate::new(&check.gate_type, Box::new(gate))));
            } else if let Some(gate) = created.next() {
                gates.push(gate);
            }
        }
        gates
    }
}

/// The profiles of a partial run: the named ones, else `edit`.
fn partial_profiles(options: &CheckRunOptions) -> Vec<String> {
    if options.profiles.is_empty() {
        vec![EDIT_PROFILE.to_owned()]
    } else {
        options.profiles.clone()
    }
}

fn plan_of<'a>(check: &GateConfiguration, plan: &'a PartialCheckPlan) -> Option<&'a GatePlan> {
    plan.plan_of(&check.name)
}

fn skipped(check: &GateConfiguration, plan: &PartialCheckPlan) -> bool {
    check.enabled && plan_of(check, plan).is_some_and(|gate| gate.scope == Scope::Skip)
}

fn narrowed(check: &GateConfiguration, plan: &PartialCheckPlan) -> GateConfiguration {
    let Some(gate) = plan_of(check, plan).filter(|gate| gate.scope == Scope::Narrow) else {
        return check.clone();
    };
    if check.gate_type == "secrets" {
        return check.clone();
    }
    let base = check.partial.as_ref().filter(|partial| !partial.command.is_empty()).map_or(&check.command, |partial| &partial.command);
    if base.is_empty() && crate::domain::node_tools::TYPES.contains(&check.gate_type.as_str()) {
        return check.clone();
    }
    GateConfiguration { command: base.iter().chain(&gate.args).cloned().collect(), ..check.clone() }
}

/// Labels each result with the plan's decision and records the edited paths.
fn scoped(report: CheckReport, plan: &PartialCheckPlan, edited: &[PathBuf]) -> CheckReport {
    let root = report.project.root.clone();
    let results = report
        .results
        .into_iter()
        .map(|result| {
            let scope = plan.plan_of(&result.name).map(|gate| match gate.scope {
                Scope::Skip => GateScope::Skipped,
                Scope::Narrow => GateScope::Narrowed,
                Scope::Full => GateScope::Full,
            });
            match scope {
                Some(scope) => result.with_scope(scope),
                None => result,
            }
        })
        .collect();
    let mut reported: Vec<String> = Vec::new();
    for path in edited {
        let text = paths::reported(&root, &paths::normalize(path));
        if !reported.contains(&text) {
            reported.push(text);
        }
    }
    CheckReport { results, partial_paths: reported, ..report }
}

#[cfg(test)]
mod tests {
    #[test]
    fn limited_caps_what_each_gate_lists_and_zero_lists_all() {
        use crate::domain::finding::{Finding, FindingSeverity, GateFindings};
        use crate::domain::finding::SeverityThreshold;
        let finding = Finding {
            tool: "ward".to_owned(),
            rule_id: "r".to_owned(),
            severity: FindingSeverity::Error,
            message: "m".to_owned(),
            file: None,
            line: None,
            column: None,
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
            assumptions: Vec::new(),
        };
        let gate = GateResult { findings: GateFindings::of(vec![finding; 3]), ..GateResult::new("ward", GateStatus::Failed) };
        let listed = |limit: usize| limited(vec![gate.clone()], limit, &[])[0].findings.visible(SeverityThreshold::Info).items.len();
        assert_eq!((listed(2), listed(0)), (2, 3));
    }

    use super::*;
    use crate::application::gates::NativeGates;
    use crate::application::runner::NoProgress;
    use crate::domain::config::PartialGateConfiguration;
    use crate::domain::gate::{GateResult, GateStatus};
    use crate::domain::process::{CommandExecutor, CommandResult};
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    struct Inspect(Option<Project>);

    impl ProjectInspection for Inspect {
        fn detect(&self, _: &Path) -> Option<Project> {
            self.0.clone()
        }
    }

    struct Fixed(WardConfiguration);

    impl ConfigurationReader for Fixed {
        fn read(&self, file: &Path) -> Result<WardConfiguration, WardError> {
            // The real reader takes the file, not its directory.
            assert!(file.ends_with(FILE_NAME), "read a configuration from {}", file.display());
            Ok(self.0.clone())
        }
    }

    struct Everything;

    impl PathExistence for Everything {
        fn exists(&self, _: &Path) -> bool {
            true
        }
        fn canonical(&self, path: &Path) -> PathBuf {
            paths::normalize(path)
        }
    }

    struct Commands(Rc<RefCell<Vec<Vec<String>>>>);

    impl CommandExecutor for Commands {
        fn execute(&self, command: &[String], _: &Path) -> CommandResult {
            self.0.borrow_mut().push(command.to_vec());
            CommandResult::finished(0, "", "", Duration::ZERO)
        }
    }

    struct Focused(Rc<RefCell<Vec<Focus>>>);

    impl NativeGates for Focused {
        fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
            self.0.borrow_mut().push(focus.clone());
            Box::new(Named(check.name.clone()))
        }
    }

    struct Named(String);

    impl QualityGate for Named {
        fn name(&self) -> &str {
            &self.0
        }
        fn execute(&self, _: &Project) -> GateResult {
            GateResult::new(&self.0, GateStatus::Passed)
        }
    }

    struct Setup {
        service: CheckService,
        commands: Rc<RefCell<Vec<Vec<String>>>>,
        focus: Rc<RefCell<Vec<Focus>>>,
    }

    fn project() -> Project {
        Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None)
    }

    fn check(name: &str, gate_type: &str, profiles: &[&str], paths: Option<&[&str]>) -> GateConfiguration {
        let partial = paths.map(|matches| PartialGateConfiguration {
            matches: matches.iter().map(|m| (*m).to_owned()).collect(),
            full: Vec::new(),
            args: vec!["{paths}".to_owned()],
            item: "{path}".to_owned(),
            separator: None,
            command: Vec::new(),
        });
        GateConfiguration {
            gate_type: gate_type.to_owned(),
            profiles: profiles.iter().map(|p| (*p).to_owned()).collect(),
            partial,
            ..GateConfiguration::simple(name, true, &["tool"])
        }
    }

    fn setup(found: Option<Project>, checks: Vec<GateConfiguration>) -> Setup {
        let commands = Rc::new(RefCell::new(Vec::new()));
        let focus: Rc<RefCell<Vec<Focus>>> = Rc::new(RefCell::new(Vec::new()));
        let factory = GateFactory::new(Rc::new(Commands(Rc::clone(&commands))), Box::new(Focused(Rc::clone(&focus))));
        let configuration = WardConfiguration { checks, max_findings: 50, cache: Default::default() };
        let service = CheckService::new(Box::new(Inspect(found)), Box::new(Fixed(configuration)), factory, Box::new(Everything));
        Setup { service, commands, focus }
    }

    fn options(profiles: &[&str]) -> CheckRunOptions {
        CheckRunOptions { profiles: profiles.iter().map(|p| (*p).to_owned()).collect(), ..CheckRunOptions::default() }
    }

    struct Turbo;

    impl ProjectInspection for Turbo {
        fn detect(&self, start: &Path) -> Option<Project> {
            let member = Project::new(start.to_path_buf(), Language::Python, BuildTool::Pip, Framework::None);
            Some(if start == Path::new("/p") { Project { task_runner: TaskRunner::Turbo, ..member } } else { member })
        }
    }

    struct OneMember;

    impl ProjectDiscovery for OneMember {
        fn nested(&self, _: &Path) -> Vec<Project> {
            Vec::new()
        }
        fn own_language_members(&self, root: &Path) -> Vec<Project> {
            vec![Project::new(root.join("api"), Language::Python, BuildTool::Pip, Framework::None)]
        }
    }

    #[test]
    fn a_named_gate_runs_in_a_turborepo_member_that_defines_it() {
        let setup = setup(None, vec![check("a", "command", &["default"], None)]);
        let service = CheckService { inspection: Box::new(Turbo), ..setup.service }.with_members(Rc::new(OneMember));
        let named = CheckRunOptions { gates: vec!["a".to_owned()], ..options(&[]) };
        let report = service.check(Path::new("/p"), &named, &mut NoProgress).unwrap();
        assert!(report.passed());
        assert_eq!(setup.commands.borrow().len(), 2);
    }

    /// Every file but the member's `ward.toml`.
    struct RootOnly;

    impl PathExistence for RootOnly {
        fn exists(&self, path: &Path) -> bool {
            !path.starts_with("/p/api")
        }
        fn canonical(&self, path: &Path) -> PathBuf {
            paths::normalize(path)
        }
    }

    /// The configuration of the root and that of the member, which may not read.
    struct Members {
        root: Result<WardConfiguration, WardError>,
        member: Result<WardConfiguration, WardError>,
    }

    impl ConfigurationReader for Members {
        fn read(&self, file: &Path) -> Result<WardConfiguration, WardError> {
            if file.starts_with("/p/api") { self.member.clone() } else { self.root.clone() }
        }
    }

    fn configured(checks: Vec<GateConfiguration>) -> Result<WardConfiguration, WardError> {
        Ok(WardConfiguration { checks, max_findings: 50, cache: Default::default() })
    }

    fn gate() -> Vec<GateConfiguration> {
        vec![check("a", "command", &["default", "edit"], Some(&["**"]))]
    }

    fn turbo(reader: Members) -> (CheckService, Rc<RefCell<Vec<Vec<String>>>>) {
        let setup = setup(None, Vec::new());
        let service = CheckService { inspection: Box::new(Turbo), reader: Box::new(reader), ..setup.service };
        (service.with_members(Rc::new(OneMember)), setup.commands)
    }

    /// The errors of a full run, of a partial run without paths and of one with an edit in the member.
    fn errors(service: &CheckService, options: &CheckRunOptions) -> [String; 3] {
        let inside = [PathBuf::from("/p/api/a.py")];
        [
            service.check(Path::new("/p"), options, &mut NoProgress),
            service.check_partial(Path::new("/p"), &[], options, &mut NoProgress),
            service.check_partial(Path::new("/p"), &inside, options, &mut NoProgress),
        ]
        .map(|result| result.unwrap_err().0)
    }

    #[test]
    fn a_turborepo_member_without_a_configuration_stops_the_run_before_any_gate() {
        let (service, commands) = turbo(Members { root: configured(gate()), member: configured(gate()) });
        let service = CheckService { existence: Box::new(RootOnly), ..service };
        let expected = "Turborepo member api has no ward.toml. Run 'ward init' in api, then run the check again.";
        assert_eq!(errors(&service, &options(&[])), [expected; 3]);
        assert!(commands.borrow().is_empty());
        // An edit outside the member does not need its file.
        assert!(service.check_partial(Path::new("/p"), &[PathBuf::from("/p/a.py")], &options(&[]), &mut NoProgress).is_ok());
    }

    #[test]
    fn a_turborepo_member_whose_configuration_does_not_read_stops_the_run_before_any_gate() {
        let (service, commands) = turbo(Members { root: configured(gate()), member: Err(WardError::new("broken")) });
        assert_eq!(errors(&service, &options(&[])), ["Turborepo member api: broken"; 3]);
        let named = CheckRunOptions { gates: vec!["a".to_owned()], ..options(&[]) };
        assert_eq!(errors(&service, &named), ["Turborepo member api: broken"; 3]);
        assert!(commands.borrow().is_empty());
    }

    #[test]
    fn an_error_that_gives_the_file_of_the_member_is_kept_as_it_is() {
        let file = Path::new("/p").join("api").join(FILE_NAME);
        let message = format!("Could not read {}: denied", file.display());
        let (service, _) = turbo(Members { root: configured(gate()), member: Err(WardError::new(message.clone())) });
        assert_eq!(service.check(Path::new("/p"), &options(&[]), &mut NoProgress).unwrap_err().0, message);
    }

    #[test]
    fn a_profile_a_turborepo_member_does_not_have_stops_the_run_before_any_gate() {
        let root = vec![check("a", "command", &["ci"], None)];
        let (service, commands) = turbo(Members { root: configured(root), member: configured(gate()) });
        for error in errors(&service, &options(&["ci"])) {
            assert!(error.starts_with("Turborepo member api: ") && error.contains("ci"), "{error}");
        }
        assert!(commands.borrow().is_empty());
    }

    #[test]
    fn a_turborepo_member_without_an_enabled_gate_stops_the_full_run_before_any_gate() {
        let member = vec![GateConfiguration { enabled: false, ..check("a", "command", &["default"], None) }];
        let (service, commands) = turbo(Members { root: configured(gate()), member: configured(member) });
        let error = service.check(Path::new("/p"), &options(&[]), &mut NoProgress).unwrap_err().0;
        assert!(error.starts_with("Turborepo member api: No quality gates are enabled"), "{error}");
        assert!(commands.borrow().is_empty());
    }

    #[test]
    fn the_error_of_the_root_comes_before_that_of_a_turborepo_member() {
        let (service, commands) = turbo(Members { root: Err(WardError::new("root")), member: Err(WardError::new("member")) });
        let [full, partial, inside] = errors(&service, &options(&[]));
        assert_eq!([full, partial], ["root", "root"]);
        // The root does not run for an edit that is in the member alone.
        assert_eq!(inside, "Turborepo member api: member");
        assert!(commands.borrow().is_empty());
    }

    #[test]
    fn a_turborepo_run_with_a_configured_member_runs_the_root_then_the_member() {
        let (service, commands) = turbo(Members { root: configured(gate()), member: configured(gate()) });
        let report = service.check(Path::new("/p"), &options(&[]), &mut NoProgress).unwrap();
        let names: Vec<&str> = report.results.iter().map(|result| result.name.as_str()).collect();
        assert_eq!(names, ["a", "api: a"]);
        assert_eq!(commands.borrow().len(), 2);
    }

    #[test]
    fn a_directory_without_a_project_is_an_error_that_names_it() {
        let setup = setup(None, Vec::new());
        let error = setup.service.check(Path::new("/x"), &options(&[]), &mut NoProgress).unwrap_err();
        assert_eq!(error.0, "No supported project detected in /x.");
    }

    #[test]
    fn the_offline_option_reaches_the_shared_run_mode_for_full_and_partial_runs() {
        let mode = Rc::new(RunMode::default());
        let setup = setup(Some(project()), vec![check("a", "command", &["default", "edit"], None)]);
        let service = setup.service.with_run_mode(Rc::clone(&mode));
        let offline = CheckRunOptions { offline: true, ..options(&[]) };
        service.check(Path::new("/p"), &offline, &mut NoProgress).unwrap();
        assert!(mode.offline());
        service.check_partial(Path::new("/p"), &[], &options(&[]), &mut NoProgress).unwrap();
        assert!(!mode.offline());
        service.check_partial(Path::new("/p"), &[], &offline, &mut NoProgress).unwrap();
        assert!(mode.offline());
    }

    #[test]
    fn a_full_run_executes_the_selected_command_gates() {
        let setup = setup(Some(project()), vec![check("a", "command", &["default"], None), check("b", "command", &["ci"], None)]);
        let report = setup.service.check(Path::new("/p"), &options(&[]), &mut NoProgress).unwrap();
        assert_eq!(report.results.len(), 1);
        assert_eq!(setup.commands.borrow().as_slice(), [vec!["tool".to_owned()]]);
    }

    #[test]
    fn an_edit_run_without_edit_checks_passes_without_running_anything() {
        let setup = setup(Some(project()), vec![check("a", "command", &["default"], None)]);
        let report = setup.service.check(Path::new("/p"), &options(&["edit"]), &mut NoProgress).unwrap();
        assert!(report.passed() && report.results.is_empty());
        assert!(setup.commands.borrow().is_empty());
        let partial = setup.service.check_partial(Path::new("/p"), &[], &options(&[]), &mut NoProgress).unwrap();
        assert!(partial.results.is_empty());
    }

    #[test]
    fn the_edit_profile_without_paths_skips_the_checks_that_have_a_paths_table() {
        let checks = vec![check("plain", "command", &["edit"], None), check("narrow", "command", &["edit"], Some(&["**/*.py"]))];
        let setup = setup(Some(project()), checks);
        let report = setup.service.check(Path::new("/p"), &options(&["edit"]), &mut NoProgress).unwrap();
        let statuses: Vec<GateStatus> = report.results.iter().map(|r| r.status).collect();
        assert_eq!(statuses, [GateStatus::Passed, GateStatus::Skipped]);
        assert_eq!(report.results[1].scope, Some(GateScope::Skipped));
        assert_eq!(report.results[0].scope, Some(GateScope::Full));
    }

    #[test]
    fn edited_paths_narrow_the_command_and_the_focus_of_a_native_gate() {
        let checks = vec![
            check("lint", "command", &["edit"], Some(&["**/*.py"])),
            check("secrets", "secrets", &["edit"], Some(&["**"])),
            check("docs", "command", &["edit"], Some(&["docs/**"])),
        ];
        let setup = setup(Some(project()), checks);
        let edited = [PathBuf::from("/p/src/a.py"), PathBuf::from("/p/src/../src/a.py"), PathBuf::from("/elsewhere/x")];
        let report = setup.service.check_partial(Path::new("/p"), &edited, &options(&[]), &mut NoProgress).unwrap();
        assert_eq!(setup.commands.borrow().as_slice(), [vec!["tool".to_owned(), "src/a.py".to_owned()]]);
        assert_eq!(setup.focus.borrow().as_slice(), [Focus::Analyse(vec!["src/a.py".to_owned()])]);
        let scopes: Vec<Option<GateScope>> = report.results.iter().map(|r| r.scope).collect();
        assert_eq!(scopes, [Some(GateScope::Narrowed), Some(GateScope::Narrowed), Some(GateScope::Skipped)]);
        // A path outside the project is reported as the platform writes it.
        let outside = crate::domain::paths::normalize(Path::new("/elsewhere/x")).to_string_lossy().into_owned();
        assert_eq!(report.partial_paths, ["src/a.py".to_owned(), outside]);
    }
}
