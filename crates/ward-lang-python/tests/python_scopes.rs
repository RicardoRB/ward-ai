//! The scope dump of every Python fixture equals the committed golden of the Java `ScopeDump`.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{BuiltinNames, LanguageFrontend, ScopeAnalysis};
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
