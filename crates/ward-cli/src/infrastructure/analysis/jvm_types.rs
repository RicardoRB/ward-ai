use crate::application::analysis::{LanguageTypeFacts, TypeFactsAdapters};
use crate::domain::config::WardError;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_engine::application::rule::ParseFaults;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmIndex, JvmLibrary, KotlinTypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use crate::infrastructure::project::java_release;
use ward_lang_jvm::infrastructure::types::{jdk_for_release, ClasspathLibrary};

/// The Java and Kotlin type facts of a project over the JDK image, as the release the project
/// compiles for declares the JDK classes, and over the jars of a `java-classpath` file when the
/// check has one. Without a JDK image there are none, so the type rules are not run.
pub struct JvmTypeFactsAdapters {
    /// The engine release that names the build, which the stored class models are kept under.
    release: String,
    faults: ParseFaults,
}

impl Default for JvmTypeFactsAdapters {
    /// The adapters of the package version, for a caller that keeps nothing between builds.
    fn default() -> Self {
        Self::new(env!("CARGO_PKG_VERSION"), ParseFaults::default())
    }
}

impl JvmTypeFactsAdapters {
    /// The adapters of the engine release `release`.
    #[must_use]
    pub fn new(release: impl Into<String>, faults: ParseFaults) -> Self {
        Self { release: release.into(), faults }
    }
}

impl TypeFactsAdapters for JvmTypeFactsAdapters {
    /// Where the Java release of the project is read from.
    fn configuration_files(&self) -> &'static [&'static str] {
        &["pom.xml", "build.gradle", "build.gradle.kts"]
    }

    fn languages(&self) -> &'static [AnalysisLanguage] {
        &[AnalysisLanguage::Java, AnalysisLanguage::Kotlin]
    }

    fn for_project(&self, root: &Path) -> Vec<LanguageTypeFacts> {
        facts(root, (&self.release, &self.faults), |image| image)
    }

    fn for_classpath(&self, root: &Path, file: &str) -> Result<Vec<LanguageTypeFacts>, WardError> {
        let text = fs::read_to_string(root.join(file))
            .map_err(|_| WardError::new(format!("'java-classpath' names '{file}', which cannot be read")))?;
        let entries = entries(root, &text);
        log::debug!("event=java-classpath entries={}", entries.len());
        Ok(facts(root, (&self.release, &self.faults), |image| Arc::new(ClasspathLibrary::new(image, &entries))))
    }
}

/// The Java and Kotlin facts over the library that `library` builds from the JDK classes of the
/// release of the project at `root`; none without a JDK.
fn facts(root: &Path, (release, faults): (&str, &ParseFaults), library: impl FnOnce(Arc<dyn JvmLibrary>) -> Arc<dyn JvmLibrary>) -> Vec<LanguageTypeFacts> {
    match jdk_for_release(java_release(root)) {
        Some(jdk) => {
            // One index for both: each parses the files of the other language too.
            let index = Arc::new(JvmIndex::new(library(jdk), release));
            vec![
                (AnalysisLanguage::Java, Arc::new(JavaTypeFacts::sharing(Arc::clone(&index), faults.guard(Arc::new(KotlinFrontend))))),
                (AnalysisLanguage::Kotlin, Arc::new(KotlinTypeFacts::sharing(index, faults.guard(Arc::new(JavaFrontend))))),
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
    fn the_adapter_answers_for_java_and_kotlin() {
        assert_eq!(JvmTypeFactsAdapters::default().languages(), [AnalysisLanguage::Java, AnalysisLanguage::Kotlin]);
    }

    #[test]
    fn entries_split_on_newlines_and_the_path_separator_and_resolve_against_the_root() {
        let separator = if cfg!(windows) { ';' } else { ':' };
        let text = format!("a.jar{separator}b.jar\n\n  c\n");
        let root = Path::new("/p");
        assert_eq!(entries(root, &text), [root.join("a.jar"), root.join("b.jar"), root.join("c")]);
    }

    #[test]
    fn a_missing_classpath_file_names_the_key_and_the_file() {
        let error = JvmTypeFactsAdapters::default().for_classpath(Path::new("/nowhere"), "target/classpath.txt").err().expect("error");
        assert!(error.0.contains("java-classpath") && error.0.contains("target/classpath.txt"), "{}", error.0);
    }
}
