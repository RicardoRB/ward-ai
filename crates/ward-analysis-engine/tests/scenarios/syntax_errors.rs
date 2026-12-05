//! A file that does not parse gives one finding and no rule runs on it.
use super::common::{FixedFrontend, branch, engine, finding, forbidden, leaf, support, unit};
use std::sync::Arc;
use ward_analysis_api::domain::ir::AnalysisLanguage::Python;

fn tree() -> ward_analysis_api::domain::ir::SyntaxNode {
    branch("file", vec![leaf("NAME", "x", 1, 1)])
}

#[test]
fn a_file_with_syntax_errors_gives_its_first_diagnostic_and_no_rule_runs() {
    let diagnostics = vec![
        finding("ward:syntax/error", "bad.py", 1, "first"),
        finding("ward:syntax/error", "bad.py", 2, "second"),
    ];
    let frontend = Arc::new(
        FixedFrontend::default()
            .with("bad.py", tree(), diagnostics)
            .with("good.py", tree(), vec![]),
    );
    let rule = forbidden("ward:python/names", Python, &["NAME"], "");
    let result = engine().run(
        &[unit("bad.py", Python, "x +"), unit("good.py", Python, "x")],
        &[support(Python, &frontend)],
        &[rule],
    );
    let shown: Vec<_> = result
        .findings()
        .iter()
        .map(|f| (f.file().unwrap_or(""), f.rule_id(), f.message()))
        .collect();
    assert_eq!(
        shown,
        [
            ("bad.py", "ward:syntax/error", "first"),
            ("good.py", "ward:python/names", "found x"),
        ]
    );
    assert!(result.execution_errors().is_empty());
}

#[test]
fn the_syntax_error_of_a_file_counts_once_however_many_rules_read_it() {
    let diagnostics = vec![finding("ward:syntax/error", "bad.py", 1, "first")];
    let frontend = Arc::new(FixedFrontend::default().with("bad.py", tree(), diagnostics));
    let rules = [
        forbidden("ward:python/one", Python, &["NAME"], ""),
        forbidden("ward:python/two", Python, &["NAME"], ""),
    ];
    let result = engine().run(
        &[unit("bad.py", Python, "x +")],
        &[support(Python, &frontend)],
        &rules,
    );
    assert_eq!(result.findings().len(), 1);
    assert_eq!(frontend.parses(), 1);
}
