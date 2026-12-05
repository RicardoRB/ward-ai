//! The `ward` gate: chooses the rules of the check, runs them over the project's source units and
//! reports the findings.

use super::ports::{ProjectReads, RuleToolkit};
use super::results;
use crate::domain::config::AnalysisSettings;
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::project::Project;
use std::collections::BTreeSet;
use std::path::Path;
use std::rc::Rc;
use ward_analysis_api::domain::ir::{AnalysisFinding, SourceUnit, finding_order};
use ward_analysis_engine::application::selection::RuleSet;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleCapability, RuleDefinition, RuleRunResult};

/// The findings of the `ward` rules of one check; with `focus` only those in the edited files.
pub struct AnalysisGate {
    name: String,
    settings: AnalysisSettings,
    focus: Vec<String>,
    toolkit: Rc<RuleToolkit>,
    files: ProjectReads,
}

impl AnalysisGate {
    pub fn new(
        name: &str,
        settings: AnalysisSettings,
        focus: &[String],
        toolkit: Rc<RuleToolkit>,
        files: ProjectReads,
    ) -> AnalysisGate {
        AnalysisGate { name: name.to_owned(), settings, focus: focus.to_vec(), toolkit, files }
    }

    /// The rules of the check: the file selects and tunes them, else the check's own list, else all.
    fn rule_set(&self, root: &Path) -> Result<RuleSet, Vec<String>> {
        let catalog = &self.toolkit.catalog;
        let set = match self.files.configurations.read(root, self.settings.rules_file.as_deref()) {
            Some(file) if !self.settings.rules.is_empty() => return Err(vec![both(&self.name, file.name())]),
            Some(file) => RuleSet::resolve(&file, catalog, 0, &[]),
            None => RuleSet::of(self.listed(catalog)?),
        };
        if set.problems().is_empty() { Ok(set) } else { Err(set.problems().to_vec()) }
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

    fn analyse(&self, units: &[SourceUnit], files: &ProjectFiles, rules: &[RuleDefinition], set: &RuleSet) -> RuleRunResult {
        let toolkit = &self.toolkit;
        let run = toolkit.engine.run(units, &toolkit.frontends, rules);
        let mut findings = run.findings().to_vec();
        findings.extend(toolkit.engine.run_project_with_files(units, &toolkit.frontends, rules, files));
        findings.sort_by(finding_order);
        findings.dedup();
        let kept = self.focused(excluded(findings, set));
        RuleRunResult::new(kept, run.execution_errors().to_vec(), run.not_run().to_vec())
    }

    /// Keeps the findings in the edited files. Execution errors and rules that did not run stay, so
    /// unanalysed code is never a pass, even outside the edited files.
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
        let set = match self.rule_set(&project.root) {
            Ok(set) => set,
            Err(problems) => return results::configuration_error(&self.name, &problems),
        };
        let rules: Vec<RuleDefinition> = set.rules().iter().filter(|rule| rule.capability() != RuleCapability::Text).cloned().collect();
        log::debug!("event=ward-gate rules={}", rules.len());
        let read = self.files.sources.read(&project.root, &self.toolkit.languages());
        let files = read.and_then(|units| Ok((units, self.files.manifests.read(&project.root, &self.toolkit.manifests())?)));
        match files {
            Ok((units, manifests)) => results::result(&self.name, &self.analyse(&units, &manifests, &rules, &set), &rules),
            Err(error) => GateResult { summary: Some(error.0.clone()), stderr: error.0, ..GateResult::new(&self.name, GateStatus::ExecutionError) },
        }
    }
}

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

fn both(check: &str, file: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::analysis::{ProjectManifests, RuleConfigurationFiles, SourceUnits};
    use crate::domain::config::WardError;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;
    use std::sync::Arc;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, AnalysisSeverity, FindingDetail};
    use ward_analysis_api::domain::ir::SyntaxNode;
    use ward_analysis_api::domain::ir::Span;
    use ward_analysis_api::domain::port::{LanguageFrontend, ParseResult};
    use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, CheckProvider, CheckRegistry, DeclarativeRuleMatcher, FrontendSupport, RuleEngine};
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

    fn no_manifests() -> Rc<Manifests> {
        Rc::new(Manifests(Ok(ProjectFiles::empty()), RefCell::new(Vec::new())))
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
        })
    }

    fn gate(settings: AnalysisSettings, errors: &[&str], units: Result<Vec<SourceUnit>, String>, file: Option<(&str, &str)>) -> GateResult {
        let configuration = file.map(|(name, text)| (name.to_owned(), text.to_owned()));
        let files = ProjectReads { sources: Rc::new(Sources(units)), manifests: no_manifests(), configurations: Rc::new(Configuration(configuration)) };
        let gate = AnalysisGate::new("ward", settings, &[], toolkit(errors), files);
        assert_eq!(gate.name(), "ward");
        gate.execute(&Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None))
    }

    fn settings(rules: &[&str], unsupported: &[&str]) -> AnalysisSettings {
        AnalysisSettings {
            rules: rules.iter().map(|r| (*r).to_owned()).collect(),
            rules_file: None,
            unsupported: unsupported.iter().map(|r| (*r).to_owned()).collect(),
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
        assert_eq!(result.summary.as_deref(), Some("1 rule(s) not run"));
    }

    #[test]
    fn focus_keeps_only_the_findings_in_the_edited_files() {
        let finding = |file: &str| {
            let detail = FindingDetail { rule_id: "ward:python/a".to_owned(), severity: AnalysisSeverity::Error, message: "m".to_owned() };
            AnalysisFinding::new(detail, Some(file.to_owned()), Some((1, 1))).expect("finding")
        };
        let files = ProjectReads { sources: Rc::new(Sources(Ok(Vec::new()))), manifests: no_manifests(), configurations: Rc::new(Configuration(None)) };
        let focused = AnalysisGate::new("ward", settings(&[], &[]), &["a.py".to_owned()], toolkit(&[]), files);
        let kept = focused.focused(vec![finding("a.py"), finding("b.py")]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].file(), Some("a.py"));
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
        });
        let units = Ok(vec![SourceUnit::new("a.py", AnalysisLanguage::Python, "x = 1\n").expect("unit")]);
        let files = ProjectReads { sources: Rc::new(Sources(units)), manifests, configurations: Rc::new(Configuration(None)) };
        let gate = AnalysisGate::new("ward", settings(&[], &[]), &[], toolkit, files);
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
}
