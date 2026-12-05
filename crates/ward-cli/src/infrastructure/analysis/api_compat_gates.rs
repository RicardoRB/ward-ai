//! The native `api-compat` gate: Java sources compared with the sources of the latest release.
//! Every other native type goes to the gates behind this one.

use super::core_gates::into_result;
use super::jdk_image::running_jdk;
use crate::application::gates::NativeGates;
use crate::domain::config::GateConfiguration;
use crate::domain::gate::{GateResult, QualityGate};
use crate::domain::project::Project;
use std::path::Path;
use std::rc::Rc;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType};
use ward_analysis_api::domain::ir::SourceUnit;
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_lang_jvm::domain::api::{JavaApiSurfaceReader, JdkClasses};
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
    fn create(&self, check: &GateConfiguration, focus: &[String]) -> Box<dyn QualityGate> {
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
            surfaces: &JavaSurfaces { jdk: running_jdk(&ProcessRunner) },
        };
        into_result(gate.execute(&project.root))
    }
}

/// Reads the API of Java sources; Kotlin, Rust and C# files are not read yet.
struct JavaSurfaces {
    jdk: JdkClasses,
}

impl ApiSurfaces for JavaSurfaces {
    fn read(&self, _root: &Path, units: &[SourceUnit]) -> Result<Vec<ApiType>, ApiSurfaceError> {
        JavaApiSurfaceReader.read(units, &JavaFrontend, &|name| self.jdk.exists(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::gate::GateStatus;
    use crate::domain::project::{BuildTool, Framework, Language};
    use crate::infrastructure::analysis::UnavailableNativeGates;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ward-api-compat-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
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
        let result = gates.create(&check(&[]), &[]).execute(&project);
        assert_eq!(result.status, GateStatus::ExecutionError);
        assert!(result.summary.is_some_and(|text| text.contains("Git repository")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_check_with_a_command_goes_to_the_gates_behind() {
        let gates = ApiCompatNativeGates::new(Box::new(UnavailableNativeGates));
        let project = Project::new(PathBuf::from("/p"), Language::Java, BuildTool::None, Framework::None);
        let result = gates.create(&check(&["japicmp"]), &[]).execute(&project);
        assert_eq!(result.status, GateStatus::Unavailable);
    }

    #[test]
    fn the_java_reader_reads_units_and_names_a_broken_file() {
        let surfaces = JavaSurfaces { jdk: JdkClasses::bundled() };
        let unit = |text: &str| SourceUnit::new("A.java", ward_analysis_api::domain::ir::AnalysisLanguage::Java, text).ok();
        let good = unit("public class A { public void m() {} }");
        let bad = unit("public class A { void m( }");
        assert_eq!(good.map(|u| surfaces.read(Path::new("."), &[u]).map(|types| types.len())), Some(Ok(1)));
        let broken = bad.map(|u| surfaces.read(Path::new("."), &[u]));
        assert!(matches!(broken, Some(Err(ref found)) if found.path == "A.java"));
    }
}
