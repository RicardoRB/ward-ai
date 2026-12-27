//! The native `api-compat` gate: Java, Kotlin, Rust and C# sources compared with the sources of
//! the latest release.
//! Every other native type goes to the gates behind this one.

use super::core_gates::into_result;
use super::jdk_image::running_jdk;
use crate::application::gates::NativeGates;
use crate::domain::partial::Focus;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, QualityGate};
use crate::domain::project::{Language, Project};
use std::path::Path;
use std::rc::Rc;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_frontend::infrastructure::csharp::CSharpFrontend;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_frontend::infrastructure::rust::RustFrontend;
use ward_lang_csharp::domain::api::CSharpApiSurfaceReader;
use ward_lang_jvm::domain::api::{JavaApiSurfaceReader, JdkClasses, KotlinApiSurfaceReader};
use ward_lang_rust::domain::api::RustApiSurfaceReader;
use ward_native_gates::application::api_compat::ApiCompatGate;
use ward_native_gates::domain::api_compat::ApiSurfaces;
use ward_native_gates::infrastructure::api_compat::{FileSystemWorkingFiles, GitRevisionFiles};
use ward_native_gates::infrastructure::process::ProcessRunner;

pub struct ApiCompatNativeGates {
    others: Box<dyn NativeGates>,
}

impl ApiCompatNativeGates {
    pub fn new(others: Box<dyn NativeGates>) -> ApiCompatNativeGates {
        ApiCompatNativeGates { others }
    }
}

impl NativeGates for ApiCompatNativeGates {
    fn create(&self, check: &GateConfiguration, focus: &Focus) -> Box<dyn QualityGate> {
        if check.gate_type == "api-compat" && check.command.is_empty() {
            return Box::new(ApiCompatQualityGate { check: check.clone() });
        }
        self.others.create(check, focus)
    }
}

struct ApiCompatQualityGate {
    check: GateConfiguration,
}

impl QualityGate for ApiCompatQualityGate {
    fn name(&self) -> &str {
        &self.check.name
    }

    fn execute(&self, project: &Project) -> GateResult {
        let revisions = GitRevisionFiles::new(Rc::new(ProcessRunner));
        let gate = ApiCompatGate {
            name: self.check.name.clone(),
            options: self.check.api_compat.clone(),
            revisions: &revisions,
            working: &FileSystemWorkingFiles,
            surfaces: &BundledSurfaces { jdk: running_jdk(&ProcessRunner) },
            csharp: project.language == Language::CSharp || project.languages.contains(&Language::CSharp),
        };
        into_result(gate.execute(&project.root))
    }
}

/// Reads the API of Java, Kotlin, Rust and C# sources, each with its own reader.
struct BundledSurfaces {
    jdk: JdkClasses,
}

fn of_language(units: &[SourceUnit], language: AnalysisLanguage) -> Vec<SourceUnit> {
    units.iter().filter(|unit| unit.language() == language).cloned().collect()
}

impl ApiSurfaces for BundledSurfaces {
    fn read(&self, _root: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        let jdk = |name: &str| self.jdk.exists(name);
        let java = of_language(units, AnalysisLanguage::Java);
        let mut found = JavaApiSurfaceReader.read(&java, &JavaFrontend, &jdk)?;
        let kotlin = of_language(units, AnalysisLanguage::Kotlin);
        found.extend(KotlinApiSurfaceReader.read(&kotlin, &KotlinFrontend, &jdk)?);
        let rust = of_language(units, AnalysisLanguage::Rust);
        found.extend(RustApiSurfaceReader.read(&rust, &RustFrontend, &|_| false)?);
        let csharp = of_language(units, AnalysisLanguage::CSharp);
        found.extend(CSharpApiSurfaceReader.read(&csharp, &CSharpFrontend, &|_| false)?);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::GateStatus;
    use crate::domain::project::{BuildTool, Framework};
    use crate::infrastructure::analysis::UnavailableNativeGates;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-api-compat-{name}-{}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        dir
    }

    fn check(command: &[&str]) -> GateConfiguration {
        GateConfiguration { gate_type: "api-compat".to_owned(), ..GateConfiguration::simple("api-compat", true, command) }
    }

    #[test]
    fn a_folder_without_a_repository_is_an_execution_error_naming_git() {
        let dir = scratch("nogit");
        let gates = ApiCompatNativeGates::new(Box::new(UnavailableNativeGates));
        let project = Project::new(dir.clone(), Language::Java, BuildTool::None, Framework::None);
        let result = gates.create(&check(&[]), &Focus::Project).execute(&project);
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert!(result.summary.is_some_and(|text| text.contains("Git repository")));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
    }

    #[test]
    fn a_check_with_a_command_goes_to_the_gates_behind() {
        let gates = ApiCompatNativeGates::new(Box::new(UnavailableNativeGates));
        let project = Project::new(PathBuf::from("/p"), Language::Java, BuildTool::None, Framework::None);
        let result = gates.create(&check(&["japicmp"]), &Focus::Project).execute(&project);
        assert_eq!(result.status, GateStatus::Unavailable);
    }

    #[test]
    fn the_java_reader_reads_units_and_names_a_broken_file() {
        let surfaces = BundledSurfaces { jdk: JdkClasses::bundled() };
        let unit = |text: &str| SourceUnit::new("A.java", ward_analysis_api::domain::ir::AnalysisLanguage::Java, text).ok();
        let good = unit("public class A { public void m() {} }");
        let bad = unit("public class A { void m( }");
        assert_eq!(good.map(|u| surfaces.read(Path::new("."), &[u]).map(|types| types.len())), Some(Ok(1)));
        let broken = bad.map(|u| surfaces.read(Path::new("."), &[u]));
        assert!(matches!(broken, Some(Err(ref found)) if found.path == "A.java"));
    }

    #[test]
    fn java_and_csharp_units_are_read_by_their_own_readers_and_sorted_together() {
        let surfaces = BundledSurfaces { jdk: JdkClasses::bundled() };
        let units = [
            SourceUnit::new("Z.java", AnalysisLanguage::Java, "package p; public class Z {}").expect("unit"),
            SourceUnit::new("A.cs", AnalysisLanguage::CSharp, "namespace N; public class A {}").expect("unit"),
        ];
        let names: Vec<String> = surfaces.read(Path::new("."), &units).expect("readable").into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["N.A", "p.Z"]);
        let rust = SourceUnit::new("core/src/lib.rs", AnalysisLanguage::Rust, "pub fn stop() {}").expect("unit");
        let names: Vec<String> = surfaces.read(Path::new("."), &[rust]).expect("readable").into_iter().map(|t| t.name).collect();
        assert_eq!(names, ["core.<top-level>"]);
        let broken = SourceUnit::new("B.cs", AnalysisLanguage::CSharp, "class B {").expect("unit");
        assert!(matches!(surfaces.read(Path::new("."), &[broken]), Err(ref found) if found.path == "B.cs"));
    }
}
