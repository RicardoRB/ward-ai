//! Refuses an `openapi-compat` gate whose base ref Git does not know, before the run starts.

use super::ports::RevisionFiles;
use crate::application::gates::GatePreflight;
use crate::domain::config::{GateConfiguration, WardError};
use crate::domain::project::Project;
use std::rc::Rc;

pub struct OpenApiPreflight {
    revisions: Rc<dyn RevisionFiles>,
}

impl OpenApiPreflight {
    pub fn new(revisions: Rc<dyn RevisionFiles>) -> OpenApiPreflight {
        OpenApiPreflight { revisions }
    }
}

impl GatePreflight for OpenApiPreflight {
    fn verify(&self, check: &GateConfiguration, project: &Project) -> Result<(), WardError> {
        let Some(options) = check.openapi.as_ref().filter(|_| check.gate_type == "openapi-compat") else {
            return Ok(());
        };
        if self.revisions.resolve(&project.root, &options.base).is_some() {
            return Ok(());
        }
        log::info!("event=openapi-compat-refused gate={} reason=unknown-base", check.name);
        Err(WardError::new(format!("Quality gate '{}' cannot resolve base ref '{}'; set 'base' in ward.toml or fetch it.", check.name, options.base)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::openapi::RevisionReadError;
    use crate::domain::config::OpenApiSettings;
    use crate::domain::project::{BuildTool, Framework, Language};
    use std::path::{Path, PathBuf};

    struct Knows(&'static str);

    impl RevisionFiles for Knows {
        fn resolve(&self, _: &Path, revision: &str) -> Option<String> {
            (revision == self.0).then(|| "c1".to_owned())
        }
        fn merge_base(&self, _: &Path, _: &str, _: &str) -> Option<String> {
            None
        }
        fn exists(&self, _: &Path, _: &str, _: &str) -> bool {
            false
        }
        fn read(&self, _: &Path, _: &str, _: &str) -> Result<Option<String>, RevisionReadError> {
            Ok(None)
        }
    }

    fn check(kind: &str, base: &str) -> GateConfiguration {
        GateConfiguration {
            gate_type: kind.to_owned(),
            openapi: Some(OpenApiSettings { spec: "api.yaml".to_owned(), base: base.to_owned(), rules_file: None }),
            ..GateConfiguration::simple("compat", true, &[])
        }
    }

    fn verify(check: &GateConfiguration) -> Result<(), WardError> {
        let project = Project::new(PathBuf::from("/p"), Language::Python, BuildTool::Pip, Framework::None);
        OpenApiPreflight::new(Rc::new(Knows("main"))).verify(check, &project)
    }

    #[test]
    fn a_known_base_ref_passes() {
        assert!(verify(&check("openapi-compat", "main")).is_ok());
    }

    #[test]
    fn an_unknown_base_ref_stops_the_run_with_the_hint() {
        let error = verify(&check("openapi-compat", "gone")).expect_err("refused");
        assert_eq!(error.to_string(), "Quality gate 'compat' cannot resolve base ref 'gone'; set 'base' in ward.toml or fetch it.");
    }

    #[test]
    fn other_gates_are_not_asked_for_a_base() {
        assert!(verify(&check("openapi-diff", "gone")).is_ok());
        assert!(verify(&GateConfiguration::simple("lint", true, &[])).is_ok());
    }
}
