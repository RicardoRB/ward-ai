//! What the checks of one file share changes no finding: every rule run with the others finds what
//! it finds alone.

use crate::common::{engine, rules};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_engine::application::rule::CheckRegistry;
use ward_analysis_engine::domain::rule::RuleDefinition;
use ward_lang_python::application::checks::python_providers;

const FIRST: &str = "import os\nimport subprocess as sp\n\n# TODO fix\n# FIXME: later\n# x = f(1)\n# type: int\n# v\u{430}r\n#\n\ndef f(a):\n    \"\"\"Summary\n    returns:\n    x\n    Args:\n        b: none\n    \"\"\"\n    os.system(\"ls\")\n    sp.Popen(\"x\", shell=True)\n    if a:\n        y = 1\n    for i in a:\n        pass\n    print(y, i)\n    print(z)\n    z = 1\n";
const SECOND: &str = "import os\n\n\ndef g():\n    \"\"\"Does it\n\n    Parameters\n    ----------\n    \"\"\"\n    os.getcwd()\n\n\ndef h(a):\n    \"\"\"Do it.\n\n    returns:\n        x\n\n    Args\n        a: one\n    \"\"\"\n";

/// The findings of the rules of `chosen` over `sources`, in a fixed order.
fn findings(sources: &[(&str, &str)], chosen: &[RuleDefinition]) -> Vec<String> {
    let (runner, frontends) = engine(CheckRegistry::new(python_providers()).expect("registry"));
    let units: Vec<SourceUnit> = sources
        .iter()
        .map(|(path, text)| SourceUnit::new(*path, AnalysisLanguage::Python, *text).expect("unit"))
        .collect();
    let result = runner.run(&units, &frontends, chosen);
    assert!(result.execution_errors().is_empty());
    let mut found: Vec<String> = result.findings().iter().map(|finding| format!("{finding:?}")).collect();
    found.sort();
    found
}

#[test]
fn every_rule_finds_with_the_others_what_it_finds_alone() {
    let sources = [("first.py", FIRST), ("second.py", SECOND)];
    let mut all = rules();
    let together = findings(&sources, &all);
    all.reverse();
    assert_eq!(findings(&sources, &all), together);
    let mut alone: Vec<String> = all.iter().flat_map(|rule| findings(&sources, std::slice::from_ref(rule))).collect();
    alone.sort();
    assert_eq!(alone, together);
    let mut apart: Vec<String> = sources.iter().flat_map(|source| findings(std::slice::from_ref(source), &all)).collect();
    apart.sort();
    assert_eq!(apart, together);
    for rule in ["used-before-assignment", "possibly-used-before-assignment", "undefined-loop-variable", "fixme"] {
        assert!(together.iter().any(|finding| finding.contains(rule)), "{rule}");
    }
}
