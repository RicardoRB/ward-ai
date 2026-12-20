//! The walk every language's function measure shares: it finds the function nodes of a tree and
//! records where each is and how complex it is.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_native_gates::domain::coverage::Function;

/// Every node of the tree that `is_function` accepts, in document order, with the complexity
/// `complexity` gives it.
pub fn measure_functions(node: &SyntaxNode, found: &mut Vec<Function>, is_function: &dyn Fn(&SyntaxNode) -> bool, complexity: &dyn Fn(&SyntaxNode) -> u32) {
    if is_function(node) {
        let place = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        found.push(Function { start_line: place(node.span.start_line()), end_line: place(node.span.end_line()), start_column: place(node.span.start_column()), complexity: complexity(node) });
    }
    node.children.iter().for_each(|child| measure_functions(child, found, is_function, complexity));
}

/// The `(start line, complexity)` of each function `measure` finds in `source`, which `frontend` parses without a diagnostic.
#[cfg(test)]
pub fn summary_of(frontend: &impl ward_analysis_api::domain::port::LanguageFrontend, unit: (&str, ward_analysis_api::domain::ir::AnalysisLanguage), source: &str, measure: fn(&SyntaxNode, &mut Vec<Function>)) -> Vec<(u32, u32)> {
    let unit = ward_analysis_api::domain::ir::SourceUnit::new(unit.0, unit.1, source).expect("unit");
    let parsed = frontend.parse(&unit);
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let mut found = Vec::new();
    measure(&parsed.tree, &mut found);
    found.iter().map(|function| (function.start_line, function.complexity)).collect()
}
