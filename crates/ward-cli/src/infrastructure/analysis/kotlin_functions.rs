//! The functions of a Kotlin file and their cyclomatic complexity, as the `descendant-count` check of
//! `ward:kotlin/cyclomatic-complexity` counts them: 1 plus every counted node below the function,
//! nested functions and lambdas included.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_native_gates::domain::coverage::Function;

const FUNCTION: &str = "functionDeclaration";
const COUNTED: [&str; 8] = ["ifExpression", "whenEntry", "forStatement", "whileStatement", "doWhileStatement", "catchBlock", "'&&'", "'||'"];

fn count(node: &SyntaxNode) -> u32 {
    node.children.iter().map(|child| u32::from(COUNTED.contains(&child.kind.as_str())) + count(child)).sum()
}

/// Every function of the tree, in document order.
pub fn measure(node: &SyntaxNode, found: &mut Vec<Function>) {
    if node.kind == FUNCTION {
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
    use ward_frontend::infrastructure::kotlin::KotlinFrontend;

    const SOURCE: &str = "class A {\n    fun risky(a: Int, b: Int): Int {\n        var r = if (a > b && a > 0) a else b\n        for (i in 0..3) { if (i == 1 || r > 2) { r++ } }\n        do { r-- } while (r > 5)\n        while (r > 0) { r-- }\n        try { r++ } catch (e: RuntimeException) { r-- }\n        when (r) { 1 -> r++\n            else -> r-- }\n        return r\n    }\n\n    fun plain() = 1\n}\n";

    #[test]
    fn complexity_counts_decision_nodes_and_operators() {
        let unit = SourceUnit::new("A.kt", AnalysisLanguage::Kotlin, SOURCE).expect("unit");
        let parsed = KotlinFrontend.parse(&unit);
        assert!(parsed.diagnostics.is_empty());
        let mut found = Vec::new();
        measure(&parsed.tree, &mut found);
        let summary: Vec<(u32, u32)> = found.iter().map(|function| (function.start_line, function.complexity)).collect();
        // risky: if && if || catch and two when entries = 1 + 7; the tree names loops
        // `loopExpression`, which the rule does not count; plain: 1.
        assert_eq!(summary, [(2, 8), (13, 1)]);
    }
}
