//! What the `ward` gate needs from the project and from the engine.

use ward_analysis_engine::application::rule::ParseFaults;
use crate::domain::config::{CacheSettings, WardError};
use crate::domain::oversize;
use std::collections::{BTreeMap, BTreeSet};
pub use ward_native_gates::domain::target_version::TargetVersions;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{AnalysisCache, DependencySupport, TypeFacts};
use ward_analysis_engine::application::rule::{FrontendSupport, RuleEngine};
use ward_analysis_engine::application::selection::RuleConfigFile;
use ward_analysis_engine::domain::rule::architecture::ArchitectureRule;
use ward_analysis_engine::domain::rule::{ProjectFiles, RuleDefinition};

/// Whether `language` is JavaScript or TypeScript, the files that may be minified.
pub fn is_script(language: AnalysisLanguage) -> bool {
    matches!(language, AnalysisLanguage::JavaScript | AnalysisLanguage::TypeScript)
}

/// The source files of a project that are over the size limit, with their size on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooLarge {
    pub path: String,
    pub bytes: u64,
}

/// The source files of a run: the units read, and the files left unread for their size.
#[derive(Debug, Clone, Default)]
pub struct SourceFiles {
    pub units: Vec<SourceUnit>,
    pub too_large: Vec<TooLarge>,
}

/// The source files of a project.
pub trait SourceUnits {
    /// The files under `root` written in one of `languages`, sorted by root-relative path.
    ///
    /// # Errors
    /// Fails when the project cannot be listed.
    fn read(&self, root: &Path, languages: &[AnalysisLanguage]) -> Result<Vec<SourceUnit>, WardError>;

    /// The same, but a file over the read limit of its language is listed in `too_large`, not read.
    ///
    /// The limit is `oversize::read_limit`. The default reads everything, and sets apart the units
    /// whose text is over that limit.
    ///
    /// # Errors
    /// Fails when the project cannot be listed.
    fn read_files(&self, root: &Path, languages: &[AnalysisLanguage]) -> Result<SourceFiles, WardError> {
        let over = |unit: &SourceUnit| unit.text().len() as u64 > oversize::read_limit(is_script(unit.language()));
        let (large, units): (Vec<SourceUnit>, Vec<SourceUnit>) = self.read(root, languages)?.into_iter().partition(over);
        Ok(SourceFiles { units, too_large: large.iter().map(|unit| TooLarge { path: unit.path().to_owned(), bytes: unit.text().len() as u64 }).collect() })
    }

    /// Whether `read_files` would read the file at `path`, by its name alone: a file that is gone
    /// counts too.
    fn is_source(&self, _root: &Path, _path: &str, _languages: &[AnalysisLanguage]) -> bool {
        true
    }

    /// The text of the files under `root` that `names` select (an exact file name, or `*` and a
    /// suffix), by root-relative path: the project files besides the sources, such as templates.
    fn manifests(&self, _root: &Path, _names: &BTreeSet<String>) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

/// The dependency analysis of one language for a project: how its files are summarised and linked.
pub trait DependencyAdapters {
    /// The names of the build and type configuration files that the analysis reads (exact, or `*`
    /// and a suffix): an edit of one runs the whole check after it.
    fn configuration_files(&self) -> &'static [&'static str] {
        &[]
    }

    /// The support for the project at `root` made of `units`; empty when the language has none in
    /// `units`.
    fn for_project(&self, root: &Path, units: &[SourceUnit]) -> Vec<DependencySupport>;

    /// Text that changes whenever anything `for_project` reads besides the texts of `units` changes
    /// (build files, configs and what they extend): the effective layout it resolves files with.
    /// Empty for a language that reads only its units.
    fn layout_digest(&self, _root: &Path, _units: &[SourceUnit]) -> String {
        String::new()
    }
}

/// The type facts of one language.
pub type LanguageTypeFacts = (AnalysisLanguage, Arc<dyn TypeFacts>);

/// The native type facts of one or more languages for a project, as 0.12.x's
/// `AnalysisPorts.nativeTypeFacts` gives them: they read the project's declarations from its root.
pub trait TypeFactsAdapters {
    /// As [`DependencyAdapters::configuration_files`], for what the type facts read.
    fn configuration_files(&self) -> &'static [&'static str] {
        &[]
    }

    /// The languages `for_project` answers for, known without building the facts: a run builds the
    /// facts of an adapter only when a rule reads the types of one of them.
    fn languages(&self) -> &'static [AnalysisLanguage];

    /// The facts of each language they answer for the project at `root`.
    fn for_project(&self, root: &Path) -> Vec<LanguageTypeFacts>;

    /// The same, for a check whose `java-classpath` is `file`, relative to `root`: the library
    /// classes it lists are known too. Languages without a classpath answer as `for_project`.
    ///
    /// # Errors
    /// Fails when a language that reads `file` cannot read it.
    fn for_classpath(&self, root: &Path, _file: &str) -> Result<Vec<LanguageTypeFacts>, WardError> {
        Ok(self.for_project(root))
    }
}

/// Opens the analysis result cache of a project.
pub trait AnalysisCaches {
    /// The cache that keeps the outcomes of the analysis of the project at `root`, in the folder
    /// `settings` (the `[cache]` table the run read) and the environment choose.
    fn open(&self, root: &Path, settings: &CacheSettings) -> Arc<dyn AnalysisCache>;
}

/// The manifest files of a project that the project checks read, such as `package.json`.
pub trait ProjectManifests {
    /// The files under `root` whose names are in `names` (exact, or a `prefix*suffix` glob), by
    /// root-relative path, and the paths of every other file of the walk; none when `names` is empty.
    ///
    /// # Errors
    /// Fails when a folder cannot be listed or a manifest cannot be read.
    fn read(&self, root: &Path, names: &BTreeSet<String>) -> Result<ProjectFiles, WardError>;
}

/// The rule configuration file of a project.
pub trait RuleConfigurationFiles {
    /// `file` (default `ward-rules.toml`) under `root`: none when the default file does not exist,
    /// and a file that only reports a problem when a configured one cannot be used.
    fn read(&self, root: &Path, file: Option<&str>) -> Option<RuleConfigFile>;

    /// The general architecture rules of `file` (default `ward-architecture.toml`) under `root`:
    /// none when the default file does not exist, and only problems when the file cannot be used.
    fn architecture(&self, _root: &Path, _file: Option<&str>) -> Option<ArchitectureFile> {
        None
    }
}

/// The general architecture rules of a project, or the problems that keep them from running.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ArchitectureFile {
    /// The project-relative name of the file.
    pub name: String,
    /// Its rules; empty when it has a problem.
    pub rules: Vec<ArchitectureRule>,
    /// What is wrong with it, each naming the file.
    pub problems: Vec<String>,
}

impl ArchitectureFile {
    /// A file that only reports `problem`.
    #[must_use]
    pub fn unusable(name: &str, problem: &str) -> Self {
        Self { name: name.to_owned(), rules: Vec::new(), problems: vec![format!("{name}: {problem}")] }
    }
}

/// What the `ward` gate reads from a project: its sources, its manifests and its rule configuration.
#[derive(Clone)]
pub struct ProjectReads {
    pub sources: Rc<dyn SourceUnits>,
    pub manifests: Rc<dyn ProjectManifests>,
    pub configurations: Rc<dyn RuleConfigurationFiles>,
}

/// The engine of a run with the rules it can choose from and the frontends it can use.
pub struct RuleToolkit {
    pub engine: RuleEngine,
    /// The panics of the frontends that build the indexes of the project; the adapters that parse
    /// with a frontend of their own record theirs here too.
    pub faults: ParseFaults,
    pub frontends: Vec<FrontendSupport>,
    pub catalog: Vec<RuleDefinition>,
    /// The rule files that could not be read, which the gate reports instead of ignoring.
    pub catalog_errors: Vec<String>,
    /// The dependency analysis of each language that has one, for the rules that follow other files.
    pub dependencies: Vec<Box<dyn DependencyAdapters>>,
    /// The native type facts that read the project, which give a language the `Types` capability.
    pub type_facts: Vec<Box<dyn TypeFactsAdapters>>,
    /// Where the outcome of each unit is kept between runs.
    pub caches: Box<dyn AnalysisCaches>,
    /// The version of the engine, the first part of every cache key.
    pub version: String,
    /// The language version each file targets, for the rules that depend on it.
    pub targets: Box<dyn TargetVersions>,
    /// The manifests that only name what the project uses, such as templates: they configure
    /// nothing, and only rules over the whole project read them.
    pub naming_files: Vec<&'static str>,
}

impl RuleToolkit {
    pub fn languages(&self) -> Vec<AnalysisLanguage> {
        self.frontends.iter().map(FrontendSupport::language).collect()
    }

    /// The build and type configuration files that the analysis reads: the manifests of the
    /// frontends that are configuration, and what the dependency and type adapters read.
    pub fn configuration_files(&self) -> BTreeSet<String> {
        let dependencies = self.dependencies.iter().flat_map(|adapters| adapters.configuration_files());
        let types = self.type_facts.iter().flat_map(|adapters| adapters.configuration_files());
        let read = dependencies.chain(types).map(|name| (*name).to_owned());
        self.manifests().into_iter().filter(|name| !self.naming_files.contains(&name.as_str())).chain(read).collect()
    }

    /// The manifest names that the project checks of every frontend read.
    pub fn manifests(&self) -> BTreeSet<String> {
        self.frontends.iter().flat_map(|frontend| frontend.manifests().iter().cloned()).collect()
    }
}
