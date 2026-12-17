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

/// A frontend that panics on `bad.py`, as a shape pass that meets an unexpected tree would.
struct PanicsOnBad;

impl ward_analysis_api::domain::port::LanguageFrontend for PanicsOnBad {
    fn parse(&self, unit: &ward_analysis_api::domain::ir::SourceUnit) -> ward_analysis_api::domain::port::ParseResult {
        assert_ne!(unit.path(), "bad.py", "unexpected tree");
        ward_analysis_api::domain::port::ParseResult { tree: tree(), diagnostics: vec![] }
    }
}

#[test]
fn a_file_whose_frontend_panics_is_an_execution_error_and_the_other_files_are_analysed() {
    let frontend = Arc::new(PanicsOnBad) as Arc<dyn ward_analysis_api::domain::port::LanguageFrontend>;
    let support = ward_analysis_engine::application::rule::FrontendSupport::new(Python, frontend);
    let rule = forbidden("ward:python/names", Python, &["NAME"], "");
    let units = [unit("bad.py", Python, "x"), unit("good.py", Python, "x")];
    let result = engine().run(&units, std::slice::from_ref(&support), std::slice::from_ref(&rule));
    let files: Vec<_> = result.findings().iter().map(|f| f.file().unwrap_or("")).collect();
    assert_eq!(files, ["good.py"]);
    let errors: Vec<_> = result
        .execution_errors()
        .iter()
        .map(|e| (e.rule_id.as_deref(), e.path.as_deref(), e.reason.as_str()))
        .collect();
    assert_eq!(errors, [(None, Some("bad.py"), "the unit could not be parsed")]);
    // The duplicate pass skips the file too.
    assert!(engine().run_duplicates(&units, &[support], &[rule]).is_empty());
}
