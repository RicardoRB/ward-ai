//! The gate: baseline API, working-tree API, the incompatible changes between them.

use super::baseline::{Baseline, resolve};
use super::scope::{Scope, require};
use super::sources::{Sources, Tree};
use crate::domain::api_compat::{
    ApiChange, ApiCompatOptions, ApiSurfaces, RevisionFiles, WorkingFiles, compare, moved, owner,
};
use crate::domain::gate::{Finding, GateOutcome, Severity, Status};
use std::collections::BTreeMap;
use std::path::Path;
use ward_analysis_api::domain::api::ApiType;

const TOOL: &str = "ward";
const RULE_PREFIX: &str = "api-compat:";

/// The `api-compat` gate of one project.
pub struct ApiCompatGate<'a> {
    pub name: String,
    pub options: ApiCompatOptions,
    pub revisions: &'a dyn RevisionFiles,
    pub working: &'a dyn WorkingFiles,
    pub surfaces: &'a dyn ApiSurfaces,
    /// Whether the project uses C#, so its `.csproj` projects are read too.
    pub csharp: bool,
}

impl ApiCompatGate<'_> {
    /// Compares the API at the baseline with the API of the working tree under `root`.
    #[must_use]
    pub fn execute(&self, root: &Path) -> GateOutcome {
        self.compare(root).unwrap_or_else(|message| {
            log::info!("event=api-compat-unusable gate={}", self.name);
            GateOutcome::execution_error(&self.name, &message)
        })
    }

    fn compare(&self, root: &Path) -> Result<GateOutcome, String> {
        let baseline = resolve(self.revisions, root, self.options.base.as_deref())?;
        let before = self.baseline_sources(root, &baseline)?;
        if before.units.is_empty() {
            return Err(format!("The baseline {} has no sources for this project.", baseline.reference));
        }
        let now = self.working_sources(root)?;
        let baseline_api = self.surface(root, &before, &baseline.reference)?;
        let current_api = self.surface(root, &now, "the working tree")?;
        require(&self.options, &baseline_api, (&before.modules, &now.modules))?;
        let scope = Scope::of(&self.options, &baseline_api, &before.modules);
        let in_scope = |name: &str| scope.contains(name);
        log::info!(
            "event=api-compat-types baseline={} working={} modules={}",
            baseline_api.len(),
            current_api.len(),
            before.modules.len()
        );
        let mut changes = compare(&baseline_api, &current_api, &in_scope);
        changes.extend(moved(&baseline_api, &current_api, (&before.modules, &now.modules), &in_scope));
        let modules: Vec<String> = before.modules.iter().chain(&now.modules).cloned().collect();
        log_counts(&changes);
        Ok(self.outcome(&baseline, &baseline_api, &in_scope, &modules, &changes))
    }

    fn baseline_sources(&self, root: &Path, baseline: &Baseline) -> Result<Sources, String> {
        let snapshot = self.revisions.open(root, &baseline.commit);
        let tree = Tree {
            read: &|path| snapshot.read(path),
            files: &|directory| snapshot.files(directory),
            where_: format!(" at {}", baseline.reference),
            csharp: self.csharp,
        };
        tree.read_sources()
    }

    fn working_sources(&self, root: &Path) -> Result<Sources, String> {
        let tree = Tree {
            read: &|path| Ok(self.working.read(root, path)),
            files: &|directory| self.working.files(root, directory),
            where_: " in the working tree".to_owned(),
            csharp: self.csharp,
        };
        tree.read_sources()
    }

    fn surface(&self, root: &Path, sources: &Sources, at: &str) -> Result<Vec<ApiType>, String> {
        self.surfaces.read(root, &sources.units).map_err(|broken| {
            format!("Cannot read the API of {} at {at}: {}", broken.path, broken.message)
        })
    }

    fn outcome(
        &self,
        baseline: &Baseline,
        baseline_api: &[ApiType],
        in_scope: &dyn Fn(&str) -> bool,
        modules: &[String],
        changes: &[ApiChange],
    ) -> GateOutcome {
        let findings: Vec<Finding> = changes.iter().map(|c| self.finding(c, modules)).collect();
        let compared = baseline_api.iter().filter(|t| in_scope(&t.name) && t.is_visible()).count();
        let summary = if findings.is_empty() {
            format!("No incompatible change to {compared} API types since {}", baseline.reference)
        } else {
            format!("{} incompatible API change(s) since {}", findings.len(), baseline.reference)
        };
        GateOutcome {
            name: self.name.clone(),
            status: if findings.is_empty() { Status::Passed } else { Status::Failed },
            summary,
            errors: findings.len(),
            warnings: 0,
            findings,
            stderr: String::new(),
            suppressed: Vec::new(),
        }
    }

    fn finding(&self, change: &ApiChange, modules: &[String]) -> Finding {
        let module = owner(&change.location.path, modules);
        let message = if module.is_empty() {
            change.message()
        } else {
            format!("[{module}] {}", change.message())
        };
        Finding {
            gate: self.name.clone(),
            tool: TOOL.to_owned(),
            rule: format!("{RULE_PREFIX}{}", change.kind),
            severity: Severity::Error,
            message,
            file: Some(change.location.path.clone()),
            line: u32::try_from(change.location.line).ok(),
            column: u32::try_from(change.location.column).ok(),
        }
    }
}

fn log_counts(changes: &[ApiChange]) {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for change in changes {
        *counts.entry(change.kind.as_str()).or_default() += 1;
    }
    log::info!("event=api-compat-findings total={} byKind={counts:?}", changes.len());
}
