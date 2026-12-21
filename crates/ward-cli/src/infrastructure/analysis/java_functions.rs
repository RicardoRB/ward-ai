//! The functions of a Java file and their cyclomatic complexity, as the `descendant-count` check of
//! `ward:java/cyclomatic-complexity` counts them: 1 plus every counted token below the method or
//! constructor, nested classes and lambdas included.

use ward_analysis_api::domain::ir::SyntaxNode;
use super::function_measure::measure_functions;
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
    measure_functions(node, found, &|node| FUNCTIONS.contains(&node.kind.as_str()), &|node| 1 + count(node));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::analysis::function_measure::summary_of;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_frontend::infrastructure::java::JavaFrontend;

    const SOURCE: &str = "class A {\n  A(int x) { if (x > 0 && x < 9) { x++; } }\n  int risky(int a, int b) {\n    int r = a > b ? a : b;\n    for (int i = 0; i < 3; i++) { if (i == 1 || r > 2) { r++; } }\n    do { r--; } while (r > 5);\n    while (r > 0) { r--; }\n    try { r++; } catch (RuntimeException e) { r--; }\n    switch (r) { case 1: break; default: break; }\n    return r;\n  }\n  int plain() { return 1; }\n}\n";

    #[test]
    fn complexity_counts_decision_tokens_and_a_do_while_once() {
        let summary = summary_of(&JavaFrontend, ("A.java", AnalysisLanguage::Java), SOURCE, measure);
        // constructor: if + && = 3; risky: ?: for if || do-while while catch case = 1 + 8; plain: 1.
        assert_eq!(summary, [(2, 3), (3, 9), (12, 1)]);
    }
}
