//! The functions and closures of a Rust file and their cyclomatic complexity: 1 plus every decision
//! below the function, nested functions and closures left to themselves. Ward has no cyclomatic
//! rule for Rust (`ward:rust/cognitive-complexity` is another measure), so this follows the
//! `decision-points` measure of the other languages: one per `if`, `for`, `while`, match arm, `&&`
//! and `||`.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_native_gates::domain::coverage::Function;

const FUNCTIONS: [&str; 2] = ["function_", "closureExpression"];
const DECISIONS: [&str; 6] = ["ifExpression", "iteratorLoopExpression", "predicateLoopExpression", "matchArm", "'&&'", "'||'"];

fn decisions(node: &SyntaxNode) -> u32 {
    node.children.iter().filter(|child| !FUNCTIONS.contains(&child.kind.as_str())).map(|child| u32::from(DECISIONS.contains(&child.kind.as_str())) + decisions(child)).sum()
}

/// Every function and closure of the tree, in document order.
pub fn measure(node: &SyntaxNode, found: &mut Vec<Function>) {
    if FUNCTIONS.contains(&node.kind.as_str()) {
        let place = |value: usize| u32::try_from(value).unwrap_or(u32::MAX);
        found.push(Function { start_line: place(node.span.start_line()), end_line: place(node.span.end_line()), start_column: place(node.span.start_column()), complexity: 1 + decisions(node) });
    }
    node.children.iter().for_each(|child| measure(child, found));
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
    use ward_analysis_api::domain::port::LanguageFrontend;
    use ward_frontend::infrastructure::rust::RustFrontend;

    const SOURCE: &str = "struct A;\nimpl A {\n    fn risky(&self, a: i32) -> i32 {\n        let g = |x: i32| if x > 0 { 1 } else { 2 };\n        fn inner() { if true {} }\n        if a > 0 && a < 3 || a == 9 { return 1; }\n        for _ in 0..3 {}\n        while a > 1 {}\n        loop { break; }\n        match a { 1 => 1, 2 | 3 => 2, _ => g(a) }\n    }\n}\ntrait T { fn plain(&self) -> i32 { 1 } }\n";

    #[test]
    fn complexity_counts_decisions_and_leaves_closures_and_nested_functions_to_themselves() {
        let unit = SourceUnit::new("a.rs", AnalysisLanguage::Rust, SOURCE).expect("unit");
        let parsed = RustFrontend.parse(&unit);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let mut found = Vec::new();
        measure(&parsed.tree, &mut found);
        let summary: Vec<(u32, u32)> = found.iter().map(|function| (function.start_line, function.complexity)).collect();
        // risky: if && || for while 3 arms = 1 + 8; the closure: if = 2; inner: 2; plain: 1.
        assert_eq!(summary, [(3, 9), (4, 2), (5, 2), (13, 1)]);
    }
}
