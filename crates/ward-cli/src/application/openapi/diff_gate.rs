//! Reports breaking changes between the working-tree spec and the spec at a baseline commit with
//! the native `ward:openapi/*` breaking-change rules. A spec or reference that cannot be read or
//! parsed, at the baseline or in the working tree, is an execution error, never a pass.

use super::baselines::{Baseline, BaselineKind};
use super::ports::{Clock, ProjectFiles, RevisionFiles};
use crate::domain::finding::{Finding, FindingSeverity, GateFindings};
use crate::domain::gate::{GateResult, GateStatus, QualityGate};
use crate::domain::project::Project;
use std::path::Path;
use std::rc::Rc;
use ward_lang_openapi::domain::breaking::{self, BreakingFinding, DocumentPair};
use ward_lang_openapi::domain::document::{self, LoadResult, OpenApiDocument};

const TOOL: &str = "ward";

/// The ports the diff gates read through.
#[derive(Clone)]
pub struct DiffPorts {
    pub revisions: Rc<dyn RevisionFiles>,
    pub files: Rc<dyn ProjectFiles>,
    pub clock: Rc<dyn Clock>,
}

/// `openapi-diff` and `openapi-compat`.
pub struct OpenApiDiffGate {
    name: String,
    ports: DiffPorts,
    spec: String,
    baseline: BaselineKind,
}

impl OpenApiDiffGate {
    pub fn new(name: &str, ports: DiffPorts, spec: &str, baseline: BaselineKind) -> OpenApiDiffGate {
        OpenApiDiffGate { name: name.to_owned(), ports, spec: spec.to_owned(), baseline }
    }

    fn stopped(&self, status: GateStatus, summary: String) -> GateResult {
        GateResult { summary: Some(summary), ..GateResult::new(&self.name, status) }
    }

    fn compare(&self, root: &Path, commit: &str) -> GateResult {
        let revisions = Rc::clone(&self.ports.revisions);
        let unreadable = std::cell::Cell::new(false);
        let before = document::load(&self.spec, &|path| {
            revisions.read(root, commit, path).unwrap_or_else(|_| {
                unreadable.set(true);
                None
            })
        });
        if unreadable.get() {
            log::info!("event=openapi-diff-git-error gate={}", self.name);
            return self.stopped(GateStatus::ExecutionError, format!("Cannot read {} at {commit} from Git.", self.spec));
        }
        let after = document::load(&self.spec, &|path| self.ports.files.read(root, path));
        if let Some(failed) = self.load_failure(&before, &format!("at {commit}")) {
            return failed;
        }
        if let Some(failed) = self.load_failure(&after, "in the working tree") {
            return failed;
        }
        match (before.document, after.document) {
            (Some(base), Some(revision)) => self.report(base, revision),
            _ => self.stopped(GateStatus::ExecutionError, "the spec could not be loaded".to_owned()),
        }
    }

    fn load_failure(&self, result: &LoadResult, place: &str) -> Option<GateResult> {
        let first = result.errors.first()?;
        log::info!("event=openapi-diff-load-error gate={} problems={}", self.name, result.errors.len());
        Some(GateResult {
            summary: Some(format!("{} ({place})", first.describe())),
            stderr: result.errors.iter().map(|error| error.describe()).collect::<Vec<_>>().join("\n"),
            ..GateResult::new(&self.name, GateStatus::ExecutionError)
        })
    }

    fn report(&self, base: OpenApiDocument, revision: OpenApiDocument) -> GateResult {
        let Some(today) = self.ports.clock.today() else {
            return self.stopped(GateStatus::ExecutionError, "the system clock holds no date Ward can read".to_owned());
        };
        let found = breaking::run(&DocumentPair::new(base, revision, today));
        log::info!("event=openapi-diff-done gate={} findings={}", self.name, found.len());
        let findings: Vec<Finding> = found.iter().map(|breaking| self.finding(breaking)).collect();
        let count = findings.len();
        let (status, summary) = if count == 0 {
            (GateStatus::Passed, "No breaking changes.".to_owned())
        } else {
            (GateStatus::Failed, format!("{count} breaking change{}.", if count == 1 { "" } else { "s" }))
        };
        GateResult {
            summary: Some(summary),
            errors: Some(u32::try_from(count).unwrap_or(u32::MAX)),
            findings: GateFindings::of(findings),
            ..GateResult::new(&self.name, status)
        }
    }

    fn finding(&self, breaking: &BreakingFinding) -> Finding {
        let anchor = breaking.at().anchor();
        Finding {
            tool: TOOL.to_owned(),
            rule_id: breaking.rule_id().to_owned(),
            severity: FindingSeverity::Error,
            message: breaking.message().to_owned(),
            file: Some(breaking.at().file.clone()),
            line: u32::try_from(anchor.start_line()).ok(),
            column: u32::try_from(anchor.start_column()).ok(),
            help_uri: None,
            path: Vec::new(),
            flow_confidence: None, certainty: crate::domain::finding::Certainty::High, test_code: false,
            assumptions: Vec::new(),
        }
    }
}

impl QualityGate for OpenApiDiffGate {
    fn name(&self) -> &str {
        &self.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let root = project.root.as_path();
        if !self.ports.files.exists(root, &self.spec) {
            log::info!("event=openapi-diff-refused gate={} reason=no-spec", self.name);
            return self.stopped(GateStatus::Failed, format!("The OpenAPI spec {} does not exist.", self.spec));
        }
        if let BaselineKind::BaseBranch(base) = &self.baseline
            && self.ports.revisions.resolve(root, base).is_none()
        {
            let message = format!("Quality gate '{}' cannot resolve base ref '{base}'; set 'base' in ward.toml or fetch it.", self.name);
            return GateResult { stderr: message.clone(), summary: Some(message), ..GateResult::new(&self.name, GateStatus::ExecutionError) };
        }
        match self.baseline.resolve(self.ports.revisions.as_ref(), root) {
            Baseline::Stop { status, summary, reason } => {
                log::info!("event=openapi-baseline gate={} status=none reason={reason}", self.name);
                self.stopped(status, summary)
            }
            Baseline::At(commit) if !self.ports.revisions.exists(root, &commit, &self.spec) => {
                log::info!("event=openapi-baseline gate={} status=none reason=new-spec revision={commit}", self.name);
                self.stopped(GateStatus::Passed, format!("No baseline: {} does not exist at {commit}, so it is new.", self.spec))
            }
            Baseline::At(commit) => {
                log::info!("event=openapi-baseline gate={} status=found revision={commit}", self.name);
                self.compare(root, &commit)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::openapi::RevisionReadError;
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use ward_lang_openapi::domain::breaking::CivilDate;
    use crate::application::openapi::Clock;
    use crate::domain::finding::SeverityThreshold;
    use crate::domain::project::{BuildTool, Framework, Language};

    const BASE: &str = "openapi: 3.0.0\ninfo: {title: t, version: '1'}\npaths:\n  /pets:\n    get:\n      responses:\n        '200': {description: ok}\n";
    const REMOVED: &str = "openapi: 3.0.0\ninfo: {title: t, version: '1'}\npaths: {}\n";

    struct Today;

    impl Clock for Today {
        fn today(&self) -> Option<CivilDate> {
            CivilDate::new(2026, 11, 12)
        }
    }

    struct Tree(BTreeMap<String, String>);

    impl ProjectFiles for Tree {
        fn exists(&self, _: &Path, path: &str) -> bool {
            self.0.contains_key(path)
        }

        fn read(&self, _: &Path, path: &str) -> Option<String> {
            self.0.get(path).cloned()
        }
    }

    /// `head` is the commit of `HEAD`; each commit maps to the files it holds; a commit named
    /// `broken` exists but Git cannot read its files.
    struct History {
        head: Option<&'static str>,
        merge_base: Option<&'static str>,
        parent: Option<&'static str>,
        commits: BTreeMap<&'static str, BTreeMap<String, String>>,
    }

    impl RevisionFiles for History {
        fn resolve(&self, _: &Path, revision: &str) -> Option<String> {
            match revision {
                "HEAD" => self.head.map(str::to_owned),
                "main" => Some("base".to_owned()),
                other if other.ends_with("^1") => self.parent.map(str::to_owned),
                _ => None,
            }
        }

        fn merge_base(&self, _: &Path, _: &str, _: &str) -> Option<String> {
            self.merge_base.map(str::to_owned)
        }

        fn exists(&self, _: &Path, commit: &str, path: &str) -> bool {
            commit == "broken" || self.commits.get(commit).is_some_and(|files| files.contains_key(path))
        }

        fn read(&self, _: &Path, commit: &str, path: &str) -> Result<Option<String>, RevisionReadError> {
            if commit == "broken" {
                return Err(RevisionReadError);
            }
            Ok(self.commits.get(commit).and_then(|files| files.get(path).cloned()))
        }
    }

    fn files(text: &str) -> BTreeMap<String, String> {
        BTreeMap::from([("api.yaml".to_owned(), text.to_owned())])
    }

    fn run(kind: BaselineKind, history: History, working: BTreeMap<String, String>) -> GateResult {
        let ports = DiffPorts { revisions: Rc::new(history), files: Rc::new(Tree(working)), clock: Rc::new(Today) };
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        OpenApiDiffGate::new("diff", ports, "api.yaml", kind).execute(&project)
    }

    fn history(head: &'static str) -> History {
        History { head: Some(head), merge_base: None, parent: None, commits: BTreeMap::from([("c1", files(BASE))]) }
    }

    #[test]
    fn a_removed_path_since_the_last_commit_is_a_breaking_change() {
        let result = run(BaselineKind::LastCommit, history("c1"), files(REMOVED));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Failed, Some("1 breaking change.")));
        let visible = result.findings.visible(SeverityThreshold::Info);
        let finding = visible.items[0];
        assert_eq!(finding.file.as_deref(), Some("api.yaml"));
        assert!(finding.rule_id.starts_with("ward:openapi/"));
    }

    #[test]
    fn an_unchanged_spec_passes() {
        let result = run(BaselineKind::LastCommit, history("c1"), files(BASE));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Passed, Some("No breaking changes.")));
    }

    #[test]
    fn a_repository_without_commits_has_no_baseline() {
        let result = run(BaselineKind::LastCommit, History { head: None, ..history("c1") }, files(BASE));
        assert_eq!(result.status, GateStatus::Passed);
        assert!(result.summary.unwrap().starts_with("No baseline: the repository has no commits"));
    }

    #[test]
    fn a_spec_that_is_new_at_the_baseline_passes() {
        let mut empty = history("c1");
        empty.commits = BTreeMap::from([("c1", BTreeMap::new())]);
        let result = run(BaselineKind::LastCommit, empty, files(BASE));
        assert_eq!(result.summary.as_deref(), Some("No baseline: api.yaml does not exist at c1, so it is new."));
    }

    #[test]
    fn a_missing_spec_fails_and_names_the_file() {
        let result = run(BaselineKind::LastCommit, history("c1"), BTreeMap::new());
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::Failed, Some("The OpenAPI spec api.yaml does not exist.")));
    }

    #[test]
    fn a_file_git_cannot_read_is_an_execution_error() {
        let result = run(BaselineKind::LastCommit, history("broken"), files(BASE));
        assert_eq!((result.status, result.summary.as_deref()), (GateStatus::ExecutionError, Some("Cannot read api.yaml at broken from Git.")));
    }

    #[test]
    fn a_spec_that_does_not_parse_is_an_execution_error_in_either_side() {
        let working = run(BaselineKind::LastCommit, history("c1"), files("a: 1\n b: 2\n"));
        assert_eq!(working.status, GateStatus::ExecutionError);
        assert!(working.summary.unwrap().ends_with("(in the working tree)"));
        let mut broken = history("c1");
        broken.commits = BTreeMap::from([("c1", files("openapi: 3.0.0\npaths:\n  /a:\n    $ref: 'gone.yaml'\n"))]);
        let at_base = run(BaselineKind::LastCommit, broken, files(BASE));
        assert_eq!(at_base.status, GateStatus::ExecutionError);
        assert!(at_base.summary.unwrap().ends_with("(at c1)"));
    }

    #[test]
    fn compat_compares_with_the_merge_base_with_the_base_ref() {
        let mut feature = history("head");
        feature.merge_base = Some("c1");
        let result = run(BaselineKind::BaseBranch("main".to_owned()), feature, files(REMOVED));
        assert_eq!(result.status, GateStatus::Failed);
    }

    #[test]
    fn compat_without_a_merge_base_fails_and_says_how_to_fetch() {
        let result = run(BaselineKind::BaseBranch("main".to_owned()), history("head"), files(BASE));
        assert_eq!(result.status, GateStatus::Failed);
        assert!(result.summary.unwrap().starts_with("No merge base between HEAD and main"));
    }

    #[test]
    fn compat_on_the_base_branch_compares_with_the_first_parent() {
        let mut on_main = history("c1");
        on_main.merge_base = Some("c1");
        on_main.parent = Some("c1");
        assert_eq!(run(BaselineKind::BaseBranch("main".to_owned()), on_main, files(REMOVED)).status, GateStatus::Failed);
        let mut first = history("c1");
        first.merge_base = Some("c1");
        let result = run(BaselineKind::BaseBranch("main".to_owned()), first, files(BASE));
        assert_eq!(result.summary.as_deref(), Some("No earlier revision to compare with: HEAD is the first commit."));
    }

    #[test]
    fn compat_with_an_unknown_base_ref_is_a_configuration_error() {
        struct Unknown(History);
        impl RevisionFiles for Unknown {
            fn resolve(&self, root: &Path, revision: &str) -> Option<String> {
                (revision != "gone").then(|| self.0.resolve(root, revision)).flatten()
            }
            fn merge_base(&self, root: &Path, a: &str, b: &str) -> Option<String> {
                self.0.merge_base(root, a, b)
            }
            fn exists(&self, root: &Path, c: &str, p: &str) -> bool {
                self.0.exists(root, c, p)
            }
            fn read(&self, root: &Path, c: &str, p: &str) -> Result<Option<String>, RevisionReadError> {
                self.0.read(root, c, p)
            }
        }
        let ports = DiffPorts { revisions: Rc::new(Unknown(history("c1"))), files: Rc::new(Tree(files(BASE))), clock: Rc::new(Today) };
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        let result = OpenApiDiffGate::new("compat", ports, "api.yaml", BaselineKind::BaseBranch("gone".to_owned())).execute(&project);
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert_eq!(result.summary.as_deref(), Some("Quality gate 'compat' cannot resolve base ref 'gone'; set 'base' in ward.toml or fetch it."));
    }
}
