//! The scope dump of every Python fixture equals the committed golden of the Java `ScopeDump`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ProjectContext, ScopeAnalysis, WorkLimit};
use ward_analysis_api::domain::scope::dump;
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::scopes::PythonScopes;

fn scopes_of(source: &str) -> String {
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).unwrap();
    let tree = PythonFrontend.parse(&unit).tree;
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    dump(&PythonScopes::new(none).analyze(&unit, &tree))
}

#[test]
fn every_fixture_gives_the_java_dump() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/scopes");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".py"))
        .collect();
    names.sort();
    assert_eq!(names.len(), 5);
    for name in names {
        let source = fs::read_to_string(folder.join(&name)).unwrap();
        let golden = fs::read_to_string(folder.join(name.replace(".py", ".scopes"))).unwrap();
        assert_eq!(scopes_of(&source), golden, "{name}");
    }
}

/// The digest of what a project of `files` declares for the scopes.
fn project_digest_of(files: &[(&str, AnalysisLanguage)]) -> String {
    let units = files.iter().map(|(path, language)| SourceUnit::new(*path, *language, "x = 1\n").unwrap()).collect();
    let project = ProjectContext::new(units, BTreeMap::new(), Arc::new(PythonFrontend), Arc::new(WorkLimit::serial()));
    let none: Arc<dyn BuiltinNames> = Arc::new(|_: &BTreeSet<String>| BTreeSet::new());
    PythonScopes::new(none).for_project(&project).unwrap().project_digest()
}

#[test]
fn only_python_files_are_modules_of_the_project() {
    let base = project_digest_of(&[("app/main.py", AnalysisLanguage::Python)]);
    let with_java = project_digest_of(&[("app/main.py", AnalysisLanguage::Python), ("app/Main.java", AnalysisLanguage::Java), ("web/page.ts", AnalysisLanguage::TypeScript)]);
    assert_eq!(with_java, base);
    let with_python = project_digest_of(&[("app/main.py", AnalysisLanguage::Python), ("app/util.py", AnalysisLanguage::Python)]);
    assert_ne!(with_python, base);
}
