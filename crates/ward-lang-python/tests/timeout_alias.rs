#![forbid(unsafe_code)]

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_frontend::infrastructure::python::PythonFrontend;
use ward_lang_python::domain::checks::timeout_error_alias;

/// The version and message of each finding of the source.
fn found(source: &str) -> Vec<(u32, String)> {
    let tree = PythonFrontend::shape_text(source).expect("parses");
    let unit = SourceUnit::new("m.py", AnalysisLanguage::Python, source).expect("unit");
    timeout_error_alias(&tree, &unit).into_iter().map(|hit| (hit.target_needed, hit.value)).collect()
}

fn versions(source: &str) -> Vec<u32> {
    found(source).into_iter().map(|(version, _)| version).collect()
}

#[test]
fn each_alias_needs_the_version_that_made_it_the_built_in_class() {
    let source = "import socket\nimport asyncio as aio\nfrom asyncio.exceptions import TimeoutError as Slow\ntry:\n    pass\nexcept socket.timeout:\n    pass\nexcept aio.TimeoutError:\n    pass\nexcept Slow:\n    pass\n";
    assert_eq!(versions(source), [310, 311, 311]);
}

#[test]
fn a_clause_with_both_aliases_reports_the_one_the_older_python_has() {
    let source = "import socket, asyncio\ntry:\n    pass\nexcept (asyncio.TimeoutError, socket.timeout):\n    pass\n";
    let findings = found(source);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0], (310, "socket.timeout is an alias of the built-in TimeoutError since Python 3.10; use TimeoutError".to_owned()));
}

#[test]
fn an_imported_built_in_name_is_advised_to_be_dropped() {
    let source = "from asyncio import TimeoutError\ntry:\n    pass\nexcept TimeoutError:\n    pass\n";
    assert_eq!(found(source), [(311, "asyncio.TimeoutError is an alias of the built-in TimeoutError since Python 3.11; drop the import and use the built-in TimeoutError".to_owned())]);
}

#[test]
fn the_advice_needs_the_name_to_be_the_built_in_class() {
    let replaced = "import socket\nfrom asyncio import TimeoutError\nraise socket.timeout()\n";
    assert_eq!(versions(replaced), [311]);
    let own = "import socket\nclass TimeoutError(Exception):\n    pass\nraise socket.timeout()\n";
    assert_eq!(versions(own), Vec::<u32>::new());
}
