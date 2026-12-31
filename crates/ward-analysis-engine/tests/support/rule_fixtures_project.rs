//! The fixtures of a rule that reads a project: the files beside the fixture are the project, and
//! only the findings of the fixture itself are compared. A fixture test includes this file with
//! `#[path]` at the root of its crate, as `rule_fixtures_project`, with `rule_fixtures`,
//! `rule_fixtures_case`, `rule_fixtures_sweep` and `rule_fixtures_views`.

use crate::rule_fixtures::{case_names, fixtures_dir, position};
use crate::rule_fixtures_case::CaseRunner;
use crate::rule_fixtures_sweep::Sweep;
use crate::rule_fixtures_views::all_findings;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{DependencySupport, WorkLimit};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The extensions of the files that a project rule reads for names alone.
const NAMED_EXTENSIONS: [&str; 2] = ["pyx", "pxd"];

/// The frontends told what the files of `units` declare, as a check of a real project gives them.
pub fn project_supports(supports: &[FrontendSupport], units: &[SourceUnit]) -> Vec<FrontendSupport> {
    let limit = Arc::new(WorkLimit::serial());
    supports.iter().map(|support| support.for_units(units, &BTreeMap::new(), &limit)).collect()
}

/// How a language reads its fixtures as projects: the files `<stem>_peer.<extension>` beside a
/// fixture are the rest of its project.
pub struct ProjectFixtures {
    pub engine: (RuleEngine, Vec<FrontendSupport>),
    /// The checks the registry knows.
    pub known: Vec<String>,
    pub language: AnalysisLanguage,
    pub extension: [&'static str; 1],
    pub rules: Vec<RuleDefinition>,
    pub repository: PathBuf,
    pub dependencies: Vec<DependencySupport>,
    /// The path a file is analysed under.
    pub unit_path: fn(&Path) -> String,
    /// The frontends a project of these units is analysed with.
    pub scoped: fn(&[FrontendSupport], &[SourceUnit]) -> Vec<FrontendSupport>,
}

impl ProjectFixtures {
    /// The files `<stem>_peer.<extension>` beside `file`: the other half of a project rule's fixture.
    fn peers(&self, file: &Path) -> Vec<SourceUnit> {
        let stem = file.file_stem().expect("stem").to_string_lossy().into_owned();
        let peer = file.with_file_name(format!("{stem}_peer.{}", self.extension[0]));
        fs::read_to_string(&peer)
            .ok()
            .and_then(|text| SourceUnit::new((self.unit_path)(&peer), self.language, &text).ok())
            .into_iter()
            .collect()
    }
}

impl ProjectFixtures {
    /// The files `<stem>_peer.<extension>` beside `file` that no rule analyses, such as the
    /// sources of a compiled dialect.
    fn named_peers(&self, file: &Path) -> BTreeMap<String, String> {
        let stem = file.file_stem().expect("stem").to_string_lossy().into_owned();
        NAMED_EXTENSIONS
            .iter()
            .filter_map(|extension| {
                let peer = file.with_file_name(format!("{stem}_peer.{extension}"));
                Some(((self.unit_path)(&peer), fs::read_to_string(&peer).ok()?))
            })
            .collect()
    }
}

impl CaseRunner for ProjectFixtures {
    fn extensions(&self) -> &[&str] {
        &self.extension
    }

    fn cases(&self, directory: &Path) -> Vec<String> {
        let mut found = case_names(directory, self.extensions());
        found.insert(0, String::new());
        found
    }

    fn positions(&self, rule: &RuleDefinition, file: &Path) -> Result<Vec<String>, String> {
        let text = fs::read_to_string(file).expect("fixture");
        let name = (self.unit_path)(file);
        let mut units = vec![SourceUnit::new(&name, self.language, &text).expect("unit")];
        units.extend(self.peers(file));
        let supports = (self.scoped)(&self.engine.1, &units);
        let found = all_findings(&self.engine.0, &units, &supports, rule, &self.dependencies, &self.named_peers(file))?;
        Ok(found
            .iter()
            .filter(|f| f.file().is_none_or(|path| path == name))
            .filter(|f| f.rule_id() == rule.id())
            .map(position)
            .collect())
    }
}

impl Sweep for ProjectFixtures {
    fn rules(&self) -> Vec<RuleDefinition> {
        self.rules.clone()
    }

    fn directory_of(&self, rule: &RuleDefinition) -> PathBuf {
        fixtures_dir(&self.repository, rule)
    }

    fn known(&self) -> &[String] {
        &self.known
    }
}
