//! The SBOM and the license notice over the dependency inventory of the project's build tool.

use super::dependency_gates::{native_project, Locations};
use crate::application::documents::{Document, Documents};
use crate::domain::project::Project;
use std::rc::Rc;
use ward_native_gates::application::license::Document as NativeDocument;
use ward_native_gates::infrastructure::bootstrap::{notice_service, sbom_service};
use ward_native_gates::infrastructure::process::ProcessRunner;

pub struct NativeDocuments {
    locations: Locations,
    version: String,
}

impl NativeDocuments {
    pub fn new(locations: Locations, version: &str) -> NativeDocuments {
        NativeDocuments { locations, version: version.to_owned() }
    }
}

fn document(native: NativeDocument) -> Document {
    Document { content: native.content, warnings: native.warnings }
}

impl Documents for NativeDocuments {
    fn sbom(&self, project: &Project, scopes: &[String], name: Option<&str>) -> Result<Document, String> {
        let service = sbom_service(Rc::new(ProcessRunner), &self.locations.home, self.locations.gradle_home.as_deref(), false, &self.version);
        service.generate(&native_project(project), scopes, name).map(document).map_err(|error| error.to_string())
    }

    fn notice(&self, project: &Project, scopes: &[String]) -> Result<Document, String> {
        let service = notice_service(Rc::new(ProcessRunner), &self.locations.home, self.locations.gradle_home.as_deref(), false);
        service.generate(&native_project(project), scopes).map(document).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::PathBuf;

    fn documents() -> NativeDocuments {
        NativeDocuments::new(Locations { home: PathBuf::from("/nonexistent-ward-home"), gradle_home: None }, "9.9.9")
    }

    fn project(label: &str, requirements: &str) -> (Project, PathBuf) {
        let dir = std::env::temp_dir().join(format!("ward-documents-{}-{label}", std::process::id()));
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        assert!(std::fs::write(dir.join("requirements.txt"), requirements).is_ok());
        (Project::new(dir.clone(), Language::Python, BuildTool::Pip, Framework::None), dir)
    }

    #[test]
    fn the_sbom_lists_the_pinned_packages_and_names_the_root() {
        let (project, dir) = project("pinned", "alpha==1.0\n");
        let sbom = documents().sbom(&project, &[], Some("app")).expect("sbom");
        let notice = documents().notice(&project, &[]).expect("notice");
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(sbom.content.contains("\"bomFormat\": \"CycloneDX\"") && sbom.content.contains("pkg:pypi/alpha@1.0") && sbom.content.contains("\"name\": \"app\""), "{}", sbom.content);
        assert!(sbom.content.contains("9.9.9"));
        assert!(notice.content.contains("alpha"), "{}", notice.content);
    }

    #[test]
    fn an_unusable_inventory_is_the_message_of_the_command() {
        let (project, dir) = project("range", "alpha>=1.0\n");
        let error = documents().sbom(&project, &[], None).expect_err("an unpinned requirement");
        let notice = documents().notice(&project, &[]);
        crate::infrastructure::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(&dir));
        assert!(error.starts_with("Cannot read the dependencies of "), "{error}");
        assert!(notice.is_err());
    }
}
