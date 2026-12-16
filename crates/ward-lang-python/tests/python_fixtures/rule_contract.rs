//! The contract for a rule author: a taint rule is a rule file and a specification, with no engine
//! code. Its files run through the taint preparation that files of one dependency component and
//! the rules of one file share, and the tests build every shared part again for each file alone
//! (the `verify-shared` feature of the engine), so a shared part that a new rule would change
//! fails here by its name.

use super::common::engine;
use std::collections::BTreeMap;
use std::sync::Arc;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::{ProjectContext, WorkLimit};
use ward_analysis_engine::application::rule::{CheckProvider, CheckRegistry, CoreCheckProvider, FrontendSupport, RuleFile, TaintCheckProvider};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::application::checks::PythonCheckProvider;
use ward_lang_python::application::checks::taint::python_spec_source;

const RULE: &str = r#"
[[rules]]
id = "ward:python/contract-flow"
language = "python"
capability = "TAINT"
severity = "error"
category = "security"
body = '''
check = "taint"
specs = ["taint/test/contract.toml"]
message = "{source} reaches {sink}"
'''
"#;

const SPEC: &str = r#"
[[sources]]
kind = "call"
name = "fetch"

[[sinks]]
kind = "call"
name = "store"
arguments = [0]
"#;

/// `a` and `b` import each other, so they form one dependency component; `c` reads both alone.
/// The value of `fetch()` passes through `relay` of `a` and `keep` of `b` before it is stored.
const FILES: [(&str, &str); 4] = [
    ("pkg/__init__.py", ""),
    ("pkg/a.py", "from pkg import b\n\n\ndef relay(value):\n    return b.keep(value)\n"),
    ("pkg/b.py", "from pkg import a\n\n\ndef keep(value):\n    return value\n\n\ndef run():\n    store(a.relay(fetch()))\n"),
    ("pkg/c.py", "from pkg import a\n\n\ndef go():\n    store(a.relay(fetch()))\n\n\ndef safe():\n    store(a.relay(\"constant\"))\n"),
];

fn places() -> Vec<String> {
    let source = python_spec_source();
    let spec = Arc::new(move |path: &str| if path == "taint/test/contract.toml" { Some(SPEC.to_owned()) } else { source(path) });
    let providers: Vec<Box<dyn CheckProvider>> = vec![Box::new(CoreCheckProvider), Box::new(PythonCheckProvider), Box::new(TaintCheckProvider::new(spec))];
    let (runner, frontends) = engine(CheckRegistry::new(providers).expect("registry"));
    let units: Vec<SourceUnit> = FILES.iter().map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Python, *text).expect("unit")).collect();
    let project = ProjectContext { units: units.clone(), files: BTreeMap::new(), frontend: Arc::new(PythonFrontend), limit: Arc::new(WorkLimit::serial()) };
    let frontends: Vec<FrontendSupport> = frontends.iter().map(|support| support.for_project(&project)).collect();
    let rules = RuleFile::read("contract.toml", RULE).expect("rule file");
    let result = runner.run(&units, &frontends, &rules);
    assert!(result.execution_errors().is_empty(), "{:?}", result.execution_errors());
    result.findings().iter().map(|f| format!("{}:{}", f.file().unwrap_or_default(), f.line().unwrap_or(0))).collect()
}

#[test]
fn a_new_taint_rule_needs_only_its_rule_file_and_specification_to_run_through_the_shared_preparation() {
    assert_eq!(places(), ["pkg/b.py:9", "pkg/c.py:5"]);
}
