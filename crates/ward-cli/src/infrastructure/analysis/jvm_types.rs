use crate::application::analysis::{LanguageTypeFacts, TypeFactsAdapters};
use crate::domain::config::WardError;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmLibrary, KotlinTypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::infrastructure::types::{ClasspathLibrary, JdkImage};

/// The Java and Kotlin type facts of a project over the JDK image, and over the jars of a
/// `java-classpath` file when the check has one. Without a JDK image there are none, so the type
/// rules are not run.
pub struct JvmTypeFactsAdapters;

impl TypeFactsAdapters for JvmTypeFactsAdapters {
    fn for_project(&self, _root: &Path) -> Vec<LanguageTypeFacts> {
        facts(|image| image)
    }

    fn for_classpath(&self, root: &Path, file: &str) -> Result<Vec<LanguageTypeFacts>, WardError> {
        let text = fs::read_to_string(root.join(file))
            .map_err(|_| WardError::new(format!("'java-classpath' names '{file}', which cannot be read")))?;
        let entries = entries(root, &text);
        log::debug!("event=java-classpath entries={}", entries.len());
        Ok(facts(|image| Arc::new(ClasspathLibrary::new(image, &entries))))
    }
}

/// The Java and Kotlin facts over the library that `library` builds from the JDK image; none
/// without a JDK.
fn facts(library: impl FnOnce(Arc<dyn JvmLibrary>) -> Arc<dyn JvmLibrary>) -> Vec<LanguageTypeFacts> {
    match JdkImage::from_environment() {
        Some(image) => {
            let library = library(Arc::new(image));
            vec![
                (AnalysisLanguage::Java, Arc::new(JavaTypeFacts::new(Arc::clone(&library), Arc::new(KotlinFrontend)))),
                (AnalysisLanguage::Kotlin, Arc::new(KotlinTypeFacts::new(library, Arc::new(JavaFrontend)))),
            ]
        }
        None => {
            log::debug!("event=java-types jdk=missing");
            Vec::new()
        }
    }
}

/// The entries of a classpath file, separated by the platform path separator or by newlines;
/// a relative entry is relative to `root`.
pub fn entries(root: &Path, text: &str) -> Vec<PathBuf> {
    text.lines()
        .flat_map(|line| std::env::split_paths(line.trim()).collect::<Vec<_>>())
        .filter(|entry| !entry.as_os_str().is_empty())
        .map(|entry| root.join(entry))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_split_on_newlines_and_the_path_separator_and_resolve_against_the_root() {
        let separator = if cfg!(windows) { ';' } else { ':' };
        let text = format!("a.jar{separator}b.jar\n\n  c\n");
        let root = Path::new("/p");
        assert_eq!(entries(root, &text), [root.join("a.jar"), root.join("b.jar"), root.join("c")]);
    }

    #[test]
    fn a_missing_classpath_file_names_the_key_and_the_file() {
        let error = JvmTypeFactsAdapters.for_classpath(Path::new("/nowhere"), "target/classpath.txt").err().expect("error");
        assert!(error.0.contains("java-classpath") && error.0.contains("target/classpath.txt"), "{}", error.0);
    }
}
