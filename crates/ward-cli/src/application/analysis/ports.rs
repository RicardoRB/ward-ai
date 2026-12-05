//! What the `ward` gate needs from the project and from the engine.

use crate::domain::config::WardError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, DependencySupport};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::application::selection::RuleConfigFile;
use ward_analysis_engine::domain::rule::RuleDefinition;

/// The source files of a project.
pub trait SourceUnits {
    /// The files under `root` written in one of `languages`, sorted by root-relative path.
    ///
    /// # Errors
    /// Fails when the project cannot be listed.
    fn read(&self, root: &Path, languages: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError>;

    /// The text of the files under `root` that `names` select (an exact file name, or `*` and a
    /// suffix), by root-relative path: the project files besides the sources, such as templates.
    fn manifests(&self, _root: &Path, _names: &BTreeSet<String>) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

/// The dependency analysis of one language for a project: how its files are summarised and linked.
pub trait DependencyAdapters {
    /// The support for the project at `root` made of `units`; empty when the language has none in
    /// `units`.
    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport>;
}

/// Opens the analysis result cache of a project.
pub trait AnalysisCaches {
    /// The cache that keeps the outcomes of the analysis of the project at `root`.
    fn open(&self, root: &Path) -> Arc<dyn AnalysisCache>;
}

/// The rule configuration file of a project.
pub trait RuleConfigurationFiles {
    /// `file` (default `ward-rules.toml`) under `root`: none when the default file does not exist,
    /// and a file that only reports a problem when a configured one cannot be used.
    fn read(&self, root: &Path, file: Option<&str>) -> Option<RuleConfigFile>;
}

/// The engine of a run with the rules it can choose from and the frontends it can use.
pub struct RuleToolkit {
    pub engine: RuleEngine,
    pub frontends: Vec<FrontendSupport>,
    pub catalog: Vec<RuleDefinition>,
    /// The rule files that could not be read, which the gate reports instead of ignoring.
    pub catalog_errors: Vec<String>,
    /// The dependency analysis of each language that has one, for the rules that follow other files.
    pub dependencies: Vec<Box<dyn DependencyAdapters>>,
    /// Where the outcome of each unit is kept between runs.
    pub caches: Box<dyn AnalysisCaches>,
    /// The version of the engine, the first part of every cache key.
    pub version: String,
}

impl RuleToolkit {
    pub fn languages(&self) -> Vec<AnalysisLanguage> {
        self.frontends.iter().map(FrontendSupport::language).collect()
    }
}
