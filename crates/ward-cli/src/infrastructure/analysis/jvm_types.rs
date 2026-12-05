//! The native Java type facts of the `ward` gate: the classes of the JDK image, and those of the
//! jars and directories that the `java-classpath` file lists. No process runs.

use crate::application::analysis::{ClasspathFacts, ClasspathTypes};
use crate::domain::config::WardError;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use ward_analysis_api::application::sha256;
use ward_analysis_api::domain::ir::AnalysisLanguage;
use ward_analysis_api::domain::port::{LanguageFrontend, TypeFacts};
use ward_analysis_engine::application::rule::FrontendSupport;
use ward_analysis_engine::domain::rule::RuleCapability;
use ward_lang_jvm::domain::flow::JavaControlFlow;
use ward_lang_jvm::domain::types::{JavaTypeFacts, JvmLibrary};
use ward_lang_jvm::infrastructure::types::{ClasspathLibrary, JdkImage};

/// The Java support: its control flow, the taint and data-flow rules, and the type facts over the
/// JDK image. Without a JDK image the support has no type facts, so its type rules are not run.
pub fn java_support(frontend: Arc<dyn LanguageFrontend>) -> FrontendSupport {
    let support = FrontendSupport::new(AnalysisLanguage::Java, frontend)
        .with_flow(Arc::new(JavaControlFlow))
        .with_capabilities([RuleCapability::Taint, RuleCapability::Dataflow, RuleCapability::Cfg]);
    match JdkImage::from_environment() {
        Some(image) => support.with_type_facts(Arc::new(JavaTypeFacts::new(Arc::new(image)))),
        None => {
            log::debug!("event=java-types jdk=missing");
            support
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

/// The size and the modification time of each entry, which change when a jar is rebuilt.
fn fingerprint(entries: &[PathBuf]) -> String {
    let stamp = |entry: &PathBuf| {
        let meta = fs::metadata(entry).ok();
        let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        format!("{}:{}:{:?}", entry.display(), meta.map_or(0, |m| m.len()), modified)
    };
    sha256(&entries.iter().map(stamp).collect::<Vec<_>>().join("\n"))
}

/// Reads the `java-classpath` file from the project and layers its entries over the JDK image.
pub struct JvmClasspathTypes;

impl ClasspathTypes for JvmClasspathTypes {
    fn facts(&self, root: &Path, file: &str) -> Result<ClasspathFacts, WardError> {
        let text = fs::read_to_string(root.join(file))
            .map_err(|_| WardError::new(format!("'java-classpath' names '{file}', which cannot be read")))?;
        let entries = entries(root, &text);
        let Some(image) = JdkImage::from_environment() else {
            return Ok(ClasspathFacts::default());
        };
        let library: Arc<dyn JvmLibrary> = Arc::new(ClasspathLibrary::new(Arc::new(image), &entries));
        let facts: Arc<dyn TypeFacts> = Arc::new(JavaTypeFacts::new(library));
        log::debug!("event=java-classpath entries={}", entries.len());
        Ok(ClasspathFacts { facts: vec![(AnalysisLanguage::Java, facts)], digest: fingerprint(&entries) })
    }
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
        let error = JvmClasspathTypes.facts(Path::new("/nowhere"), "target/classpath.txt").err().expect("error");
        assert!(error.0.contains("java-classpath") && error.0.contains("target/classpath.txt"), "{}", error.0);
    }
}
