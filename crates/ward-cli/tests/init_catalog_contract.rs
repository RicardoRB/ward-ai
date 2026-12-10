//! The checklist for adding a toolchain or a gate to `ward init`: every build tool is configured by
//! a toolchain setup or listed as unsupported, every gate init offers or a preset selects has a
//! gate definition, and api-compat is offered only with a release tag. See "Adding a toolchain,
//! language or tool" in AGENTS.md.
#![forbid(unsafe_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_cli::application::init::service::InitService;
use ward_cli::domain::gate_definitions;
use ward_cli::domain::init::{InitEnvironment, Preset, ToolchainSetup};
use ward_cli::domain::project::{BuildTool, Framework, Language, Project, Toolchain};
use ward_cli::infrastructure::agent::integrations;
use ward_cli::infrastructure::init::{DotnetSetup, FileConfigurationStorage, GitQualityHooks, JvmSetup, NodeSetup, OwnedSectionWriter, PythonSetup, RustSetup, SwiftSetup};
use ward_cli::infrastructure::process::ProcessCommandExecutor;
use ward_cli::infrastructure::project::FileSystemProjectDiscovery;

/// Toolchains `ward init` does not configure, by decision.
const UNSUPPORTED: [Toolchain; 2] = [Toolchain::Go, Toolchain::None];
/// Gates that were removed and must not be offered again.
const REMOVED_GATES: [&str; 3] = ["enforcer", "sonar", "zap"];
const API_COMPAT: &str = "api-compat";

/// Every build tool; the match fails to compile when a constant is added, so it cannot be left out.
fn every_build_tool() -> Vec<BuildTool> {
    let all = [
        BuildTool::Maven,
        BuildTool::Gradle,
        BuildTool::Npm,
        BuildTool::Pnpm,
        BuildTool::Yarn,
        BuildTool::Bun,
        BuildTool::Uv,
        BuildTool::Poetry,
        BuildTool::Pdm,
        BuildTool::Hatch,
        BuildTool::Pip,
        BuildTool::Go,
        BuildTool::Cargo,
        BuildTool::Dotnet,
        BuildTool::SwiftPm,
        BuildTool::Xcode,
        BuildTool::Tuist,
        BuildTool::XcodeGen,
        BuildTool::None,
    ];
    for tool in all {
        match tool {
            BuildTool::Maven | BuildTool::Gradle | BuildTool::Npm | BuildTool::Pnpm | BuildTool::Yarn | BuildTool::Bun | BuildTool::Uv | BuildTool::Poetry | BuildTool::Pdm | BuildTool::Hatch | BuildTool::Pip | BuildTool::Go | BuildTool::Cargo | BuildTool::Dotnet | BuildTool::SwiftPm | BuildTool::Xcode | BuildTool::Tuist | BuildTool::XcodeGen | BuildTool::None => {}
        }
    }
    all.to_vec()
}

/// The primary language of a project of `tool`.
fn language(tool: BuildTool) -> Language {
    match tool.toolchain() {
        Toolchain::Jvm => Language::Java,
        Toolchain::Node => Language::TypeScript,
        Toolchain::Python => Language::Python,
        Toolchain::Go => Language::Go,
        Toolchain::Rust => Language::Rust,
        Toolchain::Dotnet => Language::CSharp,
        Toolchain::Swift => Language::Swift,
        Toolchain::None => Language::Java,
    }
}

/// An environment where Git tracks an OpenAPI spec, or not, and a release tag is reachable, or not.
struct Environment {
    spec: bool,
    release_tag: bool,
}

impl InitEnvironment for Environment {
    fn openapi_spec(&self, _root: &Path) -> Option<String> {
        self.spec.then(|| "openapi.yml".to_owned())
    }

    fn fastapi_app(&self, _root: &Path) -> Option<String> {
        None
    }

    fn has_release_tag(&self, _root: &Path) -> bool {
        self.release_tag
    }
}

/// The init service with the toolchain setups of the binary (`bootstrap::init_service`).
fn service(environment: Environment) -> InitService {
    let executor = Rc::new(ProcessCommandExecutor);
    let setups: Vec<(Toolchain, Box<dyn ToolchainSetup>)> = vec![
        (Toolchain::Python, Box::new(PythonSetup::new(executor.clone()))),
        (Toolchain::Jvm, Box::new(JvmSetup::new(executor.clone()))),
        (Toolchain::Rust, Box::new(RustSetup)),
        (Toolchain::Dotnet, Box::new(DotnetSetup)),
        (Toolchain::Swift, Box::new(SwiftSetup::new(executor.clone()))),
        (Toolchain::Node, Box::new(NodeSetup::new(executor.clone()))),
    ];
    InitService::new(setups, Box::new(environment), Box::new(FileConfigurationStorage), Box::new(OwnedSectionWriter), Rc::new(integrations()), Box::new(GitQualityHooks::new(executor)), Rc::new(FileSystemProjectDiscovery))
}

/// A temporary directory, removed when dropped.
struct Directory(PathBuf);

impl Directory {
    fn new() -> Directory {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!("ward-init-catalog-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create");
        Directory(fs::canonicalize(dir).expect("temp dir"))
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
        fs::write(path, text).expect("write");
    }

    fn project(&self, tool: BuildTool, language: Language, framework: Framework) -> Project {
        Project::new(self.0.clone(), language, tool, framework)
    }
}

impl Drop for Directory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn ids(service: &InitService, project: &Project) -> Vec<String> {
    let (gates, _) = service.wizard_gates(project).unwrap_or_else(|error| panic!("{} gates: {error}", project.build_tool.display_name()));
    gates.into_iter().map(|gate| gate.id).collect()
}

#[test]
fn every_build_tool_has_an_init_setup_or_is_listed_as_unsupported() {
    let service = service(Environment { spec: false, release_tag: false });
    let directory = Directory::new();
    for tool in every_build_tool() {
        let project = directory.project(tool, language(tool), Framework::None);
        let unsupported = UNSUPPORTED.contains(&tool.toolchain());
        assert_eq!(service.supports(&project), !unsupported, "{}: supported by init", tool.display_name());
    }
}

#[test]
fn every_gate_init_offers_or_a_preset_selects_is_defined_and_no_removed_gate_comes_back() {
    let service = service(Environment { spec: true, release_tag: true });
    for tool in every_build_tool().into_iter().filter(|tool| !UNSUPPORTED.contains(&tool.toolchain())) {
        let directory = Directory::new();
        let mut project = directory.project(tool, language(tool), Framework::None);
        if tool == BuildTool::Xcode {
            // One shared scheme, as `--scheme` names it, so no xcodebuild runs.
            directory.write("Shop.xcodeproj/project.pbxproj", "// !$*UTF8*$!\n{\n}\n");
            project.xcode_scheme = Some("Shop".to_owned());
        }
        let offered = ids(&service, &project);
        assert!(!offered.is_empty(), "{} offers no gate", tool.display_name());
        for id in &offered {
            assert!(gate_definitions::is_supported(id), "gate {id} offered to {} has no gate definition", tool.display_name());
        }
        for removed in REMOVED_GATES {
            assert!(!offered.iter().any(|id| id == removed), "{} offers the removed gate {removed}", tool.display_name());
        }
        for preset in [Preset::Standard, Preset::Strict] {
            let selected = service.preset_gates(preset, &project, &[]).unwrap_or_else(|error| panic!("{} {preset:?}: {error}", tool.display_name()));
            assert!(!selected.is_empty(), "{} {preset:?} selects no gate", tool.display_name());
            for id in selected {
                assert!(gate_definitions::is_supported(&id), "gate {id} of the {preset:?} preset for {} has no gate definition", tool.display_name());
            }
        }
    }
}

#[test]
fn every_gate_offered_to_a_framework_or_language_variant_is_defined() {
    let service = service(Environment { spec: true, release_tag: true });
    let variants = [
        (BuildTool::Gradle, Language::Kotlin, Framework::None),
        (BuildTool::Gradle, Language::Kotlin, Framework::Android),
        (BuildTool::Npm, Language::JavaScript, Framework::None),
        (BuildTool::Bun, Language::JavaScript, Framework::None),
        (BuildTool::Npm, Language::TypeScript, Framework::Vue),
        (BuildTool::Npm, Language::TypeScript, Framework::Svelte),
        (BuildTool::Npm, Language::TypeScript, Framework::Astro),
        (BuildTool::Npm, Language::TypeScript, Framework::Angular),
        (BuildTool::Uv, Language::Python, Framework::Django),
        (BuildTool::Uv, Language::Python, Framework::FastApi),
        (BuildTool::Uv, Language::Python, Framework::Flask),
    ];
    for (tool, language, framework) in variants {
        let directory = Directory::new();
        let project = directory.project(tool, language, framework);
        for id in ids(&service, &project) {
            assert!(gate_definitions::is_supported(&id), "gate {id} offered to {} {} {} has no gate definition", tool.display_name(), language.display_name(), framework.display_name());
        }
    }
}

#[test]
fn api_compat_is_offered_to_java_and_kotlin_projects_with_a_release_tag_and_runs_no_command() {
    let tagged = service(Environment { spec: false, release_tag: true });
    let untagged = service(Environment { spec: false, release_tag: false });
    let maven = Directory::new();
    maven.write("pom.xml", "<project><modelVersion>4.0.0</modelVersion></project>\n");
    let gradle = Directory::new();
    gradle.write("build.gradle", "plugins { id 'java' }\n");
    let kotlin = Directory::new();
    kotlin.write("build.gradle.kts", "plugins { kotlin(\"jvm\") }\n");
    kotlin.write("src/main/kotlin/A.kt", "class A\n");
    let projects = [maven.project(BuildTool::Maven, Language::Java, Framework::None), gradle.project(BuildTool::Gradle, Language::Java, Framework::None), kotlin.project(BuildTool::Gradle, Language::Kotlin, Framework::None)];
    for project in projects {
        let name = format!("{} {}", project.build_tool.display_name(), project.language.display_name());
        assert!(ids(&tagged, &project).iter().any(|id| id == API_COMPAT), "{name}: api-compat with a release tag");
        let gate = tagged.gate(&project, API_COMPAT).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert!(gate.command.is_empty() && gate.available, "{name}: {gate:?}");
        assert!(!ids(&untagged, &project).iter().any(|id| id == API_COMPAT), "{name}: api-compat without a release tag");
    }
}

#[test]
fn api_compat_without_a_release_tag_is_refused_naming_the_tag_it_needs() {
    let untagged = service(Environment { spec: false, release_tag: false });
    let maven = Directory::new();
    maven.write("pom.xml", "<project><modelVersion>4.0.0</modelVersion></project>\n");
    let error = untagged.gate(&maven.project(BuildTool::Maven, Language::Java, Framework::None), API_COMPAT).expect_err("refused without a release tag");
    assert!(error.contains("release tag") && error.contains("v1.2.3"), "{error}");
}
