//! The classes a Java project's type facts look up by name: 0.12.x read them from the default
//! source roots of the project root only, so a file of another module is not a class of the
//! project.
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{LanguageFrontend, ProjectContext, TypeFacts};
use ward_frontend::infrastructure::java::JavaFrontend;
use ward_frontend::infrastructure::kotlin::KotlinFrontend;
use ward_lang_jvm::domain::types::JavaTypeFacts;
use ward_lang_jvm::infrastructure::types::JdkImage;

fn digest(paths: &[&str]) -> String {
    let units = paths
        .iter()
        .map(|path| {
            let name = path.rsplit('/').next().unwrap_or(path).trim_end_matches(".java");
            SourceUnit::new(*path, AnalysisLanguage::Java, format!("package p;\npublic class {name} {{}}\n")).expect("unit")
        })
        .collect();
    let frontend: Arc<dyn LanguageFrontend> = Arc::new(JavaFrontend);
    let library = Arc::new(JdkImage::from_environment().expect("a JDK to read classes from"));
    let facts = JavaTypeFacts::new(library, Arc::new(KotlinFrontend));
    let project = ProjectContext { units, files: BTreeMap::new(), frontend };
    facts.for_project(&project).expect("project facts").project_digest()
}

#[test]
fn a_class_of_another_module_is_not_looked_up() {
    let alone = digest(&["src/main/java/p/A.java"]);
    assert_eq!(digest(&["src/main/java/p/A.java", "other/src/main/java/p/B.java"]), alone);
    assert_ne!(digest(&["src/main/java/p/A.java", "src/main/java/p/B.java"]), alone);
    assert_ne!(digest(&["src/main/java/p/A.java", "src/test/java/p/B.java"]), alone);
}
