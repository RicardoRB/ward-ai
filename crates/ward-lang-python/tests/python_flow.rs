//! The control-flow dump of the fixtures equals the dump of the Java `PythonControlFlow`
//! (`PythonAnalysisDumpTest` wrote the goldens).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, render_control_flow};
use ward_analysis_api::domain::port::{ControlFlowLowering, LanguageFrontend, ProjectContext, WorkLimit};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::flow::PythonControlFlow;

fn dump(source: &str, path: &str) -> String {
    let unit = SourceUnit::new(path, AnalysisLanguage::Python, source).unwrap();
    let tree = PythonFrontend.parse(&unit).tree;
    PythonControlFlow::default()
        .lower(&unit, &tree)
        .graphs
        .iter()
        .map(render_control_flow)
        .collect()
}

fn fixture(name: &str) -> (String, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let source = fs::read_to_string(root.join("fixtures/flow").join(format!("{name}.py"))).unwrap();
    let golden =
        fs::read_to_string(root.join("golden/flow").join(format!("{name}.py.cfg"))).unwrap();
    (source, golden)
}

fn check(name: &str) {
    let (source, golden) = fixture(name);
    assert_eq!(dump(&source, &format!("/work/{name}.py")), golden);
}

#[test]
fn guards_give_the_java_control_flow() {
    check("guards");
}

#[test]
fn host_validators_give_the_java_control_flow() {
    check("hosts");
}

#[test]
fn sites_and_statements_give_the_java_control_flow() {
    check("sites");
}

#[test]
fn a_package_file_names_its_functions_after_the_module() {
    let graphs = dump("def run():\n    pass\n", "pkg/mod.py");
    assert!(graphs.contains("graph pkg.mod#run"), "{graphs}");
}

#[test]
fn a_variadic_function_gets_the_star_suffix() {
    let graphs = dump("def run(*args):\n    pass\n", "pkg/mod.py");
    assert!(graphs.contains("graph pkg.mod#run(*)"), "{graphs}");
}

#[test]
fn every_frontend_syntax_fixture_gives_the_java_control_flow() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let fixtures = tests.join("../../ward-frontend/tests/fixtures/python");
    let mut names: Vec<_> = fs::read_dir(fixtures.clone())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 26);
    for name in names {
        let source = fs::read_to_string(fixtures.join(&name)).unwrap();
        let golden =
            fs::read_to_string(tests.join("golden/flow/syntax").join(format!("{name}.cfg")))
                .unwrap();
        assert_eq!(dump(&source, &format!("/work/{name}")), golden, "{name}");
    }
}

fn digest(files: &[(&str, &str)]) -> String {
    let units: Vec<SourceUnit> = files
        .iter()
        .map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Python, *text).unwrap())
        .collect();
    let project = ProjectContext::new(units, BTreeMap::new(), Arc::new(PythonFrontend), Arc::new(WorkLimit::serial()));
    PythonControlFlow::default().for_project(&project).unwrap().project_digest()
}

#[test]
fn the_digest_of_a_file_with_no_project_facts_is_the_two_empty_sections() {
    assert_eq!(PythonControlFlow::default().project_digest(), "\nnever\n");
    assert_eq!(digest(&[("m.py", "x = 1\n")]), "\nnever\n");
}

#[test]
fn the_digest_names_the_project_enums_and_the_never_returning_functions() {
    let enums = digest(&[("pkg/colors.py", "from enum import Enum\nclass Color(Enum):\n    RED = 1\n")]);
    assert_eq!(enums, "colors.Color\npkg.colors.Color\nnever\n");
    let never = digest(&[("pkg/stop.py", "from typing import NoReturn\ndef stop() -> NoReturn:\n    raise SystemExit\n")]);
    assert_eq!(never, "\nnever\npkg.stop.stop\nstop.stop");
}

#[test]
fn the_digest_changes_with_the_facts_of_the_project() {
    let one = digest(&[("a.py", "from enum import Enum\nclass A(Enum):\n    X = 1\n")]);
    let two = digest(&[("a.py", "from enum import Enum\nclass B(Enum):\n    X = 1\n")]);
    assert_ne!(one, two);
}
