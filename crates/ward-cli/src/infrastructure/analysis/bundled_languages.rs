//! The languages of the Rust build and the one engine that runs their rules, as `BundledLanguages`
//! joins them in 0.12.x: the core checks once, then each language's own providers, in a registry
//! that rejects a check name registered twice.

use ward_analysis_engine::application::rule::ParseFaults;
use super::node_target_versions::NodeTargetVersions;
use crate::application::analysis::RuleToolkit;
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_analysis_engine::application::rule::{
    CheckProvider, CheckRegistry, CoreCheckProvider, DeclarativeRuleMatcher, FrontendSupport, ModifierTables,
    RuleEngine, SpecSource, TaintCheckProvider, parse_modifier_table,
};
use ward_analysis_engine::domain::check::ModifierTable;
use ward_analysis_engine::domain::rule::{RuleCapability, RuleDefinition};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_frontend::infrastructure::swift::SwiftFrontend;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};
use ward_lang_android::application::{AndroidXmlFrontend, android_providers};
use ward_lang_android::infrastructure::support::android_support;
use ward_lang_csharp::application::checks::csharp_providers;
use ward_lang_csharp::application::checks::taint::csharp_spec_source;
use ward_lang_csharp::application::type_declarations::StoredDeclarations;
use ward_lang_csharp::infrastructure::support::csharp_support;
use ward_lang_jvm::application::checks::taint::java_spec_source;
use ward_lang_node::application::checks::node_providers;
use ward_lang_node::application::project_facts::StoredFacts as NodeFacts;
use ward_lang_node::domain::flow::NodeControlFlow;
use ward_lang_node::infrastructure::fragment::parse_fragment;
use ward_lang_node::infrastructure::matcher::NodeRuleMatcher;
use ward_lang_node::infrastructure::support::{javascript_support, typescript_support};
use ward_lang_jvm::application::checks::java_providers;
use ward_lang_jvm::application::checks::kotlin_taint::kotlin_spec_source;
use ward_lang_jvm::domain::flow::KotlinControlFlow;
use super::csharp_types::CSharpTypeFactsAdapters;
use super::jvm_types::JvmTypeFactsAdapters;
use ward_lang_jvm::domain::kotlin_scopes::KotlinScopes;
use ward_lang_jvm::infrastructure::builtins::KotlinBuiltins;
use ward_lang_openapi::application::{OpenApiLanguageFrontend, openapi_providers};
use ward_lang_python::application::checks::python_providers;
use ward_lang_python::application::project_facts::StoredFacts;
use ward_lang_python::domain::flow::PythonControlFlow;
use ward_lang_python::domain::scopes::PythonScopes;
use ward_lang_python::infrastructure::builtins::PythonBuiltins;
use ward_lang_node::application::checks::taint::node_spec_source;
use ward_lang_python::application::checks::taint::python_spec_source;
use ward_lang_rust::application::checks::rust_providers;
use ward_lang_rust::application::checks::taint::rust_spec_source;
use ward_lang_rust::infrastructure::support::rust_support;
use ward_lang_swift::application::checks::swift_providers;
use ward_lang_swift::infrastructure::fragment::parse_fragment as parse_swift_fragment;
use ward_lang_swift::application::checks::taint::swift_spec_source;
use ward_lang_swift::application::project_flow::SwiftProjectFlow;
use ward_lang_swift::domain::scopes::SwiftScopes;
use ward_lang_swift::infrastructure::builtins::SwiftBuiltins;

use super::file_cache::FileAnalysisCaches;
use super::csharp_dependencies::CSharpDependencyAdapters;
use super::jvm_dependencies::JvmDependencyAdapters;
use super::node_dependencies::NodeDependencyAdapters;
use super::node_types::NodeTypeFactsAdapters;
use super::python_dependencies::PythonDependencyAdapters;
use super::rust_dependencies::RustDependencyAdapters;
use super::swift::{LAYOUT_FILES, SwiftDependencyAdapters, layout_of};
use ward_lang_swift::application::types::SwiftTypeFacts;
use super::rule_catalog;
use super::rule_files_bundled::{ANDROID_RULE_FILES, CSHARP_RULE_FILES, JVM_RULE_FILES, NODE_RULE_FILES, OPENAPI_RULE_FILES, PYTHON_RULE_FILES, RUST_RULE_FILES, SECRET_RULE_FILES, SWIFT_RULE_FILES};

const JAVA_MODIFIERS: &str = include_str!("../../../../../crates/ward-lang-jvm/resources/rules/modifiers/java.toml");
const KOTLIN_MODIFIERS: &str = include_str!("../../../../../crates/ward-lang-jvm/resources/rules/modifiers/kotlin.toml");
const SWIFT_MODIFIERS: &str = include_str!("../../../../../crates/ward-lang-swift/resources/rules/modifiers/swift.toml");
const CSHARP_MODIFIERS: &str = include_str!("../../../../../crates/ward-lang-csharp/resources/rules/modifiers/csharp.toml");
const TYPESCRIPT_MODIFIERS: &str = include_str!("../../../../../crates/ward-lang-node/resources/rules/modifiers/typescript.toml");
const JAVASCRIPT_MODIFIERS: &str = include_str!("../../../../../crates/ward-lang-node/resources/rules/modifiers/javascript.toml");

/// The templates that name the members of a Python project's objects, read as a source of used names.
const PYTHON_TEMPLATES: [&str; 5] = ["*.html", "*.jinja", "*.jinja2", "*.j2", "*.txt"];

/// The core provider's name: each language lists it, the registry takes it once.
const CORE: &str = "core";

/// The name of the taint provider: each language lists its own, the registry takes one.
const TAINT: &str = "taint";

/// The taint specification files of every bundled language; their paths name the language.
fn taint_specs() -> SpecSource {
    let sources = [python_spec_source(), java_spec_source(), kotlin_spec_source(), csharp_spec_source(), swift_spec_source(), rust_spec_source(), node_spec_source()];
    Arc::new(move |path: &str| sources.iter().find_map(|source| source(path)))
}

/// The check providers of every bundled language, the core ones first and once, then one taint
/// provider over the specifications of all languages.
fn providers() -> Vec<Box<dyn CheckProvider>> {
    let languages = [python_providers(), openapi_providers(), android_providers(), java_providers(), swift_providers(parse_swift_fragment), csharp_providers(std::sync::Arc::new(ward_lang_csharp::infrastructure::conditional::FrontendConditionalCode::default())), rust_providers(), node_providers(parse_fragment)];
    let own = languages.into_iter().flatten().filter(|provider| provider.name() != CORE && provider.name() != TAINT);
    std::iter::once(Box::new(CoreCheckProvider) as Box<dyn CheckProvider>)
        .chain(own)
        .chain(std::iter::once(Box::new(TaintCheckProvider::new(taint_specs())) as Box<dyn CheckProvider>))
        .collect()
}

/// The modifier table of each language that has one. Python keeps none, as its toolkit did.
struct BundledModifiers {
    java: ModifierTable,
    kotlin: ModifierTable,
    swift: ModifierTable,
    csharp: ModifierTable,
    typescript: ModifierTable,
    javascript: ModifierTable,
}

impl ModifierTables for BundledModifiers {
    fn for_language(&self, language: AnalysisLanguage) -> ModifierTable {
        match language {
            AnalysisLanguage::Java => self.java.clone(),
            AnalysisLanguage::Kotlin => self.kotlin.clone(),
            AnalysisLanguage::Swift => self.swift.clone(),
            AnalysisLanguage::CSharp => self.csharp.clone(),
            AnalysisLanguage::TypeScript => self.typescript.clone(),
            AnalysisLanguage::JavaScript => self.javascript.clone(),
            _ => ModifierTable::none(),
        }
    }
}

fn modifiers(errors: &mut Vec<String>) -> BundledModifiers {
    let mut table = |name: &str, text: &str| {
        parse_modifier_table(name, text).unwrap_or_else(|error| {
            errors.push(error.to_string());
            ModifierTable::none()
        })
    };
    BundledModifiers {
        java: table("modifiers/java.toml", JAVA_MODIFIERS),
        kotlin: table("modifiers/kotlin.toml", KOTLIN_MODIFIERS),
        swift: table("modifiers/swift.toml", SWIFT_MODIFIERS),
        csharp: table("modifiers/csharp.toml", CSHARP_MODIFIERS),
        typescript: table("modifiers/typescript.toml", TYPESCRIPT_MODIFIERS),
        javascript: table("modifiers/javascript.toml", JAVASCRIPT_MODIFIERS),
    }
}

fn rule_files() -> Vec<(&'static str, &'static str)> {
    PYTHON_RULE_FILES.iter().chain(OPENAPI_RULE_FILES).chain(JVM_RULE_FILES).chain(SWIFT_RULE_FILES).chain(CSHARP_RULE_FILES).chain(RUST_RULE_FILES).chain(NODE_RULE_FILES).chain(ANDROID_RULE_FILES).chain(SECRET_RULE_FILES).copied().collect()
}

/// The engine with every bundled frontend and rule. The secret rules are in the catalog so that
/// `ward-rules.toml` may tune them, as in 0.12.x; the `ward` gate leaves them to the `secrets` gate.
/// A rule whose check is not ported yet stays in
/// the catalog: choosing it ends in an execution error that names it, not in a silent pass.
pub fn bundled_toolkit() -> RuleToolkit {
    let (catalog, mut catalog_errors) = rule_catalog::load(&rule_files());
    let tables = modifiers(&mut catalog_errors);
    let registry = CheckRegistry::new(providers()).unwrap_or_else(|error| {
        catalog_errors.push(error.to_string());
        CheckRegistry::empty()
    });
    toolkit(registry, tables, catalog, catalog_errors)
}

fn toolkit(registry: CheckRegistry, tables: BundledModifiers, catalog: Vec<RuleDefinition>, catalog_errors: Vec<String>) -> RuleToolkit {
    let support = |language, frontend: Arc<dyn LanguageFrontend>| FrontendSupport::new(language, frontend);
    let version = cache_version(option_env!("WARD_BUILD_ID"), std::env::current_exe().ok().and_then(|exe| std::fs::metadata(exe).ok()));
    let python_facts = Arc::new(StoredFacts::new(version.clone()));
    let node_facts = Arc::new(NodeFacts::new(version.clone()));
    let faults = ParseFaults::default();
    RuleToolkit {
        naming_files: PYTHON_TEMPLATES.into_iter().chain(ward_lang_node::infrastructure::support::NAMING_FILES).collect(),
        engine: RuleEngine::new(Arc::new(NodeRuleMatcher::new(Arc::new(DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(tables)))))),
        faults: faults.clone(),
        frontends: vec![
            support(AnalysisLanguage::Python, Arc::new(PythonFrontend))
                .with_scopes(Arc::new(PythonScopes::new(Arc::new(PythonBuiltins)).with_fact_entries(python_facts.clone())))
                .with_flow(Arc::new(PythonControlFlow::default().with_fact_entries(python_facts)))
                .with_capabilities([RuleCapability::Symbols, RuleCapability::Taint])
                .with_manifests(PYTHON_TEMPLATES.map(str::to_owned)),
            support(AnalysisLanguage::OpenApi, Arc::new(OpenApiLanguageFrontend)),
            android_support(Arc::new(AndroidXmlFrontend)),
            ward_lang_jvm::infrastructure::support::java_support(Arc::new(JavaFrontend)),
            support(AnalysisLanguage::Kotlin, Arc::new(KotlinFrontend))
                .with_scopes(Arc::new(KotlinScopes::new(Arc::new(KotlinBuiltins))))
                .with_flow(Arc::new(KotlinControlFlow))
                .with_capabilities([RuleCapability::Dataflow, RuleCapability::Taint]),
            support(AnalysisLanguage::Swift, Arc::new(SwiftFrontend))
                .with_scopes(Arc::new(SwiftScopes::new(Arc::new(SwiftBuiltins))))
                .with_flow(Arc::new(SwiftProjectFlow))
                .with_capabilities([RuleCapability::Symbols, RuleCapability::Dataflow, RuleCapability::Taint])
                .with_type_facts(Arc::new(SwiftTypeFacts::new(Arc::new(layout_of))))
                .with_manifests(LAYOUT_FILES.map(str::to_owned)),
            csharp_support(Arc::new(CSharpFrontend)),
            rust_support(Arc::new(RustFrontend)),
            typescript_support(Arc::new(TypeScriptFrontend)).with_flow(Arc::new(NodeControlFlow::new().with_fact_entries(node_facts))),
            javascript_support(Arc::new(JavaScriptFrontend)),
        ],
        catalog,
        catalog_errors,
        dependencies: vec![
            Box::new(PythonDependencyAdapters),
            Box::new(SwiftDependencyAdapters),
            Box::new(CSharpDependencyAdapters),
            Box::new(JvmDependencyAdapters),
            Box::new(RustDependencyAdapters),
            Box::new(NodeDependencyAdapters::new(faults.clone())),
        ],
        type_facts: vec![Box::new(NodeTypeFactsAdapters::new(faults.clone())), Box::new(JvmTypeFactsAdapters::new(version.clone(), faults.clone())), Box::new(CSharpTypeFactsAdapters::new(Arc::new(StoredDeclarations::new(version.clone()))))],
        caches: Box::new(FileAnalysisCaches::new(None)),
        targets: Box::new(NodeTargetVersions),
        version,
    }
}

/// The version the analysis cache is keyed by: the package version and what names the build. A
/// release build is named by `WARD_BUILD_ID` (the commit it was built from), so every runner that
/// installs it shares a cache; any other build by the size and modification time of the running
/// binary, so a rebuild of the same version does not read findings an older engine wrote. Without
/// either it is the package version alone.
fn cache_version(build_id: Option<&str>, binary: Option<std::fs::Metadata>) -> String {
    let build = build_id.filter(|id| !id.is_empty()).map(|id| format!("+{id}")).or_else(|| {
        binary.map(|meta| {
            let modified = meta.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok());
            format!("+{}.{}", meta.len(), modified.map_or(0, |since| since.as_nanos()))
        })
    });
    format!("{}{}", env!("CARGO_PKG_VERSION"), build.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_build_and_type_configuration_runs_the_check_after_an_edit_in_full() {
        let files = bundled_toolkit().configuration_files();
        let kinds = [
            ["pom.xml", "build.gradle.kts", "settings.gradle"].as_slice(),
            &["package.json", "tsconfig.json", "tsconfig.*.json"],
            &["pyproject.toml", "setup.cfg"],
            &["Cargo.toml"],
            &["*.csproj", "Directory.Build.props"],
            &["Package.swift", "project.pbxproj"],
        ];
        for name in kinds.concat() {
            assert!(files.contains(name), "{name}: {files:?}");
        }
        for name in ["README.md", "index.html", "*.html", "*.txt", "*.jinja"] {
            assert!(!files.contains(name), "{name} configures nothing");
        }
    }

    #[test]
    fn the_cache_version_names_the_binary_so_a_rebuild_of_the_same_version_misses_the_cache() {
        let exe = std::fs::metadata(std::env::current_exe().unwrap()).ok();
        let version = cache_version(None, exe.clone());
        assert!(version.starts_with(concat!(env!("CARGO_PKG_VERSION"), "+")), "{version}");
        assert_eq!(cache_version(None, None), env!("CARGO_PKG_VERSION"));
        assert_eq!(cache_version(Some("abc123"), exe), concat!(env!("CARGO_PKG_VERSION"), "+abc123"), "a release build is named by its commit, not by the file it was installed as");
    }

    #[test]
    fn every_rule_file_and_modifier_table_is_read_and_the_core_checks_are_registered_once() {
        let toolkit = bundled_toolkit();
        assert!(toolkit.catalog_errors.is_empty(), "{:?}", toolkit.catalog_errors);
        assert_eq!(providers().iter().filter(|provider| provider.name() == CORE).count(), 1);
        CheckRegistry::new(providers()).expect("the providers register no name twice");
    }

    #[test]
    fn every_check_that_a_bundled_rule_names_is_registered() {
        use ward_analysis_engine::domain::rule::RuleMatcher;
        let mut errors = Vec::new();
        let tables = modifiers(&mut errors);
        let registry = CheckRegistry::new(providers()).expect("registry");
        let matcher = NodeRuleMatcher::new(Arc::new(DeclarativeRuleMatcher::with_modifiers(registry, Arc::new(tables))));
        // The secret rules are run by the `secrets` gate, which this matcher is not.
        let broken: Vec<String> = bundled_toolkit()
            .catalog
            .iter()
            .filter(|rule| !rule.id().starts_with("ward:secrets/"))
            .filter_map(|rule| matcher.compile(rule).err().map(|error| format!("{}: {error}", rule.id())))
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        assert!(broken.is_empty(), "rules whose check no group registers or cannot build: {broken:#?}");
    }

    #[test]
    fn a_bundled_rule_that_reads_facts_has_the_types_capability() {
        use ward_analysis_engine::domain::rule::{CompiledRule, RuleMatcher};
        let toolkit = bundled_toolkit();
        let mut errors = Vec::new();
        let matcher = NodeRuleMatcher::new(Arc::new(DeclarativeRuleMatcher::with_modifiers(CheckRegistry::new(providers()).expect("registry"), Arc::new(modifiers(&mut errors)))));
        assert!(errors.is_empty(), "{errors:?}");
        let mislabelled: Vec<&str> = toolkit
            .catalog
            .iter()
            .filter(|rule| rule.capability() != RuleCapability::Types)
            .filter(|rule| matcher.compile(rule).is_ok_and(|compiled: Box<dyn CompiledRule>| !compiled.needs().is_none()))
            .map(RuleDefinition::id)
            .collect();
        let reads = toolkit.catalog.iter().filter(|rule| rule.capability() == RuleCapability::Types).filter(|rule| matcher.compile(rule).is_ok_and(|compiled: Box<dyn CompiledRule>| !compiled.needs().is_none())).count();
        assert!(reads > 100, "the compiled rules are read: {reads}");
        assert!(mislabelled.is_empty(), "the gate gives facts only to languages with a Types rule: {mislabelled:?}");
    }

    #[test]
    fn java_runs_taint_and_data_flow_rules_and_has_type_facts_when_a_jdk_is_found() {
        let toolkit = bundled_toolkit();
        let java = toolkit.frontends.iter().find(|support| support.language() == AnalysisLanguage::Java).expect("java");
        assert!(java.flow().is_some());
        for capability in [RuleCapability::Taint, RuleCapability::Dataflow, RuleCapability::Cfg] {
            assert!(java.provides(capability), "{capability:?}");
        }
        assert!(java.type_facts().is_none(), "the project gives the facts, not the toolkit");
        let typed: Vec<AnalysisLanguage> = toolkit.type_facts.iter().flat_map(|adapters| adapters.for_project(std::path::Path::new("."))).map(|(language, _)| language).collect();
        let jdk = ward_lang_jvm::infrastructure::types::JdkImage::from_environment().is_some();
        assert_eq!(typed.contains(&AnalysisLanguage::Java), jdk);
        assert_eq!(typed.contains(&AnalysisLanguage::Kotlin), jdk);
    }

    #[test]
    fn a_rules_file_may_tune_a_secret_rule_that_the_ward_gate_does_not_run() {
        use ward_analysis_engine::application::selection::{RuleConfigFile, RuleSet};
        let toolkit = bundled_toolkit();
        let text = "version = 1\n[select]\npreset = \"standard\"\n[rules.secrets.generic-api-key]\nexclude-paths = [\"docs/**\"]\n";
        let set = RuleSet::resolve(&RuleConfigFile::parse("ward-rules.toml", text), &toolkit.catalog, &[]);
        assert!(set.problems().is_empty(), "{:?}", set.problems());
        assert!(set.rules().iter().any(|rule| rule.id() == "ward:secrets/generic-api-key"));
    }

    #[test]
    fn every_rule_language_has_a_frontend() {
        let toolkit = bundled_toolkit();
        let languages = toolkit.languages();
        let missing: Vec<&str> = toolkit.catalog.iter().filter(|rule| rule.capability() != RuleCapability::Text && !rule.languages().iter().any(|l| languages.contains(l))).map(RuleDefinition::id).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
