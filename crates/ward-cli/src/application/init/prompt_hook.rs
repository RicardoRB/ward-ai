//! Turns on the prompt scan of the secrets check, the table the prompt hooks read.

use crate::domain::init::{ConfigurationStorage, OwnedSection, OwnedSectionGeneration};
use crate::domain::project::ProjectInspection;
use regex::Regex;
use std::path::Path;
use std::rc::Rc;

pub const BEGIN: &str = "# ward-owned: prompt-hook v1 begin";
pub const END: &str = "# ward-owned: prompt-hook v1 end";

pub struct PromptHookConfiguration {
    detector: Rc<dyn ProjectInspection>,
    storage: Box<dyn ConfigurationStorage>,
    sections: Rc<dyn OwnedSectionGeneration>,
}

impl PromptHookConfiguration {
    pub fn new(detector: Rc<dyn ProjectInspection>, storage: Box<dyn ConfigurationStorage>, sections: Rc<dyn OwnedSectionGeneration>) -> PromptHookConfiguration {
        PromptHookConfiguration { detector, storage, sections }
    }

    /// Adds `[checks.secrets.prompts]` to the project's `ward.toml` when it has a secrets check
    /// and no such table; the line says what happened, `None` when there is no project.
    pub fn enable(&self, directory: &Path) -> Result<Option<String>, String> {
        let Some(project) = self.detector.detect(directory) else { return Ok(None) };
        let file = project.root.join("ward.toml");
        let Some(text) = self.storage.read(&file) else {
            return Ok(Some("No ward.toml: run ward init, then add [checks.secrets.prompts] to scan prompts.".to_owned()));
        };
        if !text.contains(BEGIN) && matches(r"(?m)^\[checks\.secrets\.prompts]", &text) {
            return Ok(Some("ward.toml already has a [checks.secrets.prompts] table; left unchanged.".to_owned()));
        }
        if !matches(r"(?m)^\[checks\.secrets]\s*$", &text) {
            return Ok(Some("ward.toml has no [checks.secrets] check; add one and [checks.secrets.prompts] with enabled = true to scan prompts.".to_owned()));
        }
        let section = OwnedSection { file, begin: BEGIN.to_owned(), end: END.to_owned(), body: "[checks.secrets.prompts]\nenabled = true\n".to_owned(), whole_file: false };
        self.sections.apply(&section)?;
        Ok(Some("Enabled [checks.secrets.prompts] in ward.toml.".to_owned()))
    }
}

fn matches(pattern: &str, text: &str) -> bool {
    Regex::new(pattern).is_ok_and(|regex| regex.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::agent::{FileAction, PlannedFileChange};
    use crate::domain::init::OwnedSectionChange;
    use crate::domain::project::{BuildTool, Framework, Language, Project};
    use std::cell::RefCell;
    use std::path::PathBuf;

    struct Detected;
    impl ProjectInspection for Detected {
        fn detect(&self, start: &Path) -> Option<Project> {
            Some(Project::new(start.to_path_buf(), Language::Python, BuildTool::Uv, Framework::None))
        }
    }

    struct Stored(Option<&'static str>);
    impl ConfigurationStorage for Stored {
        fn read(&self, _: &Path) -> Option<String> {
            self.0.map(str::to_owned)
        }
    }

    #[derive(Default)]
    struct Recorded(RefCell<Vec<OwnedSection>>);
    impl OwnedSectionGeneration for Recorded {
        fn plan(&self, section: &OwnedSection) -> Result<PlannedFileChange, String> {
            Ok(PlannedFileChange::new(section.file.clone(), FileAction::Create))
        }
        fn apply(&self, section: &OwnedSection) -> Result<OwnedSectionChange, String> {
            self.0.borrow_mut().push(section.clone());
            Ok(OwnedSectionChange { file: section.file.clone(), existed: true, previous: String::new(), changed: true })
        }
        fn rollback(&self, _: &OwnedSectionChange) -> Result<(), String> {
            Ok(())
        }
    }

    fn enable(toml: Option<&'static str>) -> (Option<String>, usize) {
        let sections = Rc::new(Recorded::default());
        let configuration = PromptHookConfiguration::new(Rc::new(Detected), Box::new(Stored(toml)), sections.clone());
        let line = configuration.enable(&PathBuf::from("/p")).unwrap();
        let applied = sections.0.borrow().len();
        (line, applied)
    }

    #[test]
    fn says_why_the_prompt_table_is_or_is_not_added() {
        assert_eq!(enable(None), (Some("No ward.toml: run ward init, then add [checks.secrets.prompts] to scan prompts.".to_owned()), 0));
        assert_eq!(enable(Some("[checks.secrets]\n[checks.secrets.prompts]\n")), (Some("ward.toml already has a [checks.secrets.prompts] table; left unchanged.".to_owned()), 0));
        assert!(enable(Some("[checks.lint]\n")).0.unwrap().starts_with("ward.toml has no [checks.secrets] check"));
        assert_eq!(enable(Some("[checks.secrets]\n")), (Some("Enabled [checks.secrets.prompts] in ward.toml.".to_owned()), 1));
    }
}
