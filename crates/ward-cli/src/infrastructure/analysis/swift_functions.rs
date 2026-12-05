//! The functions of a Swift file and their cyclomatic complexity, as the `decision-points` measure
//! of `ward:swift/complexity` counts them: 1 plus every decision below the function or initializer,
//! nested functions and closures left to themselves.

use ward_analysis_api::domain::ir::SyntaxNode;
use ward_native_gates::domain::coverage::Function;

const FUNCTIONS: [&str; 2] = ["function_declaration", "initializer_declaration"];
const NESTED: [&str; 3] = ["function_declaration", "initializer_declaration", "closure_expression"];
const DECISIONS: [&str; 10] = [
    "if_statement",
    "guard_statement",
    "for_in_statement",
    "while_statement",
    "repeat_while_statement",
    "catch_clause",
    "case_label",
    "conditional_operator",
    "binary_operator#&&",
    "binary_operator#||",
];

fn text_of(node: &SyntaxNode) -> String {
    node.fields.get("text").cloned().unwrap_or_else(|| node.children.iter().map(text_of).collect())
}

fn counts(child: &SyntaxNode) -> u32 {
    let by_text = format!("{}#{}", child.kind, text_of(child));
    u32::from(DECISIONS.contains(&child.kind.as_str()) || DECISIONS.contains(&by_text.as_str()))
}

fn decisions(node: &SyntaxNode) -> u32 {
    node.children.iter().filter(|child| !NESTED.contains(&child.kind.as_str())).map(|child| counts(child) + decisions(child)).sum()
}

/// Every function and initializer of the tree, in document order.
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
    use ward_frontend::infrastructure::swift::SwiftFrontend;

    const SOURCE: &str = "struct A {\n    init(x: Int) { if x > 0 && x < 9 { print(x) } }\n    func risky(a: Int, b: Int) -> Int {\n        var r = a > b ? a : b\n        guard r > 0 else { return 0 }\n        for i in 0..<3 { if i == 1 || r > 2 { r += 1 } }\n        repeat { r -= 1 } while r > 5\n        while r > 0 { r -= 1 }\n        do { try f() } catch { r = 1 }\n        switch r { case 1: break; default: break }\n        let g = { if r > 0 { print(r) } }\n        func inner() { if r > 0 { print(r) } }\n        return r\n    }\n    func plain() -> Int { 1 }\n}\n";

    #[test]
    fn complexity_counts_decisions_and_leaves_closures_and_nested_functions_to_themselves() {
        let unit = SourceUnit::new("A.swift", AnalysisLanguage::Swift, SOURCE).expect("unit");
        let parsed = SwiftFrontend.parse(&unit);
        assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
        let mut found = Vec::new();
        measure(&parsed.tree, &mut found);
        let summary: Vec<(u32, u32)> = found.iter().map(|function| (function.start_line, function.complexity)).collect();
        // init: if + && = 3; risky: ?: guard for if || repeat while catch case = 1 + 9; inner: 2; plain: 1.
        assert_eq!(summary, [(2, 3), (3, 10), (12, 2), (15, 1)]);
    }

    #[test]
    fn the_measure_keys_are_the_ones_of_the_swift_complexity_rule() {
        let rules = include_str!("../../../../../ward-lang-swift/src/main/resources/rules/swift-structural.toml");
        let keys = format!("node={}; max=10; name=function_name|initializer_head; nested={}; decisions={}", FUNCTIONS.join(","), NESTED.join(","), DECISIONS.join(","));
        assert!(rules.contains(&keys), "{keys}");
    }
}
