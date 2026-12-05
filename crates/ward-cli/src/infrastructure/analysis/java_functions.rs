//! The functions of a Java file and their cyclomatic complexity, as the `descendant-count` check of
//! `ward:java/cyclomatic-complexity` counts them: 1 plus every counted token below the method or
//! constructor, nested classes and lambdas included.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_native_gates::domain::coverage::Function;

const FUNCTIONS: [&str; 2] = ["methodDeclaration", "constructorDeclaration"];
const COUNTED: [&str; 9] = ["'if'", "'for'", "'while'", "'do'", "'case'", "'catch'", "'?'", "'&&'", "'||'"];

/// Whether `child` adds one under `parent`: a `?` needs its `:` beside it, and a `while` that
/// closes a `do` is the `do`'s.
fn counts(parent: &SyntaxNode, child: &SyntaxNode) -> bool {
    let beside = |kind: &str| parent.children.iter().any(|sibling| sibling.kind == kind);
    COUNTED.contains(&child.kind.as_str()) && (child.kind != "'?'" || beside("':'")) && (child.kind != "'while'" || !beside("'do'"))
}

fn count(node: &SyntaxNode) -> u32 {
    node.children.iter().map(|child| u32::from(counts(node, child)) + count(child)).sum()
}

/// Every method and constructor of the tree, in document order.
pub fn measure(node: &SyntaxNode, found: &mut Vec<Function>) {
    if FUNCTIONS.contains(&node.kind.as_str()) {
        let place = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        found.push(Function { start_line: place(node.span.start_line()), end_line: place(node.span.end_line()), start_column: place(node.span.start_column()), complexity: 1 + count(node) });
    }
    node.children.iter().for_each(|child| measure(child, found));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::java::JavaFrontend;

    const SOURCE: &str = "class A {\n  A(int x) { if (x > 0 && x < 9) { x++; } }\n  int risky(int a, int b) {\n    int r = a > b ? a : b;\n    for (int i = 0; i < 3; i++) { if (i == 1 || r > 2) { r++; } }\n    do { r--; } while (r > 5);\n    while (r > 0) { r--; }\n    try { r++; } catch (RuntimeException e) { r--; }\n    switch (r) { case 1: break; default: break; }\n    return r;\n  }\n  int plain() { return 1; }\n}\n";

    #[test]
    fn complexity_counts_decision_tokens_and_a_do_while_once() {
        let unit = SourceUnit::new("A.java", AnalysisLanguage::Java, SOURCE).expect("unit");
        let parsed = JavaFrontend.parse(&unit);
        assert!(parsed.diagnostics.is_empty());
        let mut found = Vec::new();
        measure(&parsed.tree, &mut found);
        let summary: Vec<(u32, u32)> = found.iter().map(|function| (function.start_line, function.complexity)).collect();
        // constructor: if + && = 3; risky: ?: for if || do-while while catch case = 1 + 8; plain: 1.
        assert_eq!(summary, [(2, 3), (3, 9), (12, 1)]);
    }
}
