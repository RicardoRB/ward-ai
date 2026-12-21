//! The functions of a C# file and their cyclomatic complexity, as the `decision-points` measure of
//! `ward:csharp/method-complexity` counts them: 1 plus every decision below the member, local
//! functions, lambdas and anonymous methods left to themselves. Constructors, accessors,
//! operators and expression-bodied members are measured too.

use ward_analysis_api::domain::ir::SyntaxNode;
use super::function_measure::measure_functions;
use ward_native_gates::domain::coverage::Function;

const FUNCTIONS: [&str; 9] = [
    "method_declaration",
    "constructor_declaration",
    "destructor_declaration",
    "local_function_declaration",
    "accessor_declaration",
    "operator_declaration",
    "conversion_operator_declaration",
    "lambda_expression",
    "anonymous_method_expression",
];
const NESTED: [&str; 3] = ["local_function_declaration", "lambda_expression", "anonymous_method_expression"];
const DECISIONS: [&str; 7] = ["if_statement", "while_statement", "do_statement", "for_statement", "foreach_statement", "specific_catch_clause", "switch_label"];

fn decisions(node: &SyntaxNode) -> u32 {
    node.children.iter().filter(|child| !NESTED.contains(&child.kind.as_str()) && !FUNCTIONS.contains(&child.kind.as_str())).map(|child| u32::from(DECISIONS.contains(&child.kind.as_str())) + decisions(child)).sum()
}

/// A property or indexer with an expression body (`=>`) has no accessor node of its own.
fn expression_bodied(node: &SyntaxNode) -> bool {
    matches!(node.kind.as_str(), "property_declaration" | "indexer_declaration") && node.children.iter().any(|body| body.kind == "property_body" && body.children.iter().any(|token| token.kind == "'=>'"))
}

/// Every function of the tree, in document order.
pub fn measure(node: &SyntaxNode, found: &mut Vec<Function>) {
    measure_functions(node, found, &|node| FUNCTIONS.contains(&node.kind.as_str()) || expression_bodied(node), &|node| 1 + decisions(node));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::analysis::function_measure::summary_of;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_frontend::infrastructure::csharp::CSharpFrontend;

    const SOURCE: &str = "class A {\n    A(int x) { if (x > 0) { } }\n    int P { get { if (f) { return 1; } return 0; } set { } }\n    int Q => 1;\n    static A operator +(A a, A b) { foreach (var i in a) { } return a; }\n    int Risky(int a) {\n        if (a > 0) { }\n        while (a > 0) { a--; }\n        for (;;) { }\n        try { } catch (Exception e) { }\n        switch (a) { case 1: break; default: break; }\n        Func<int> g = () => { if (a > 0) { } return 1; };\n        int Inner() { if (a > 0) { } return 1; }\n        return a;\n    }\n}\n";

    fn summary() -> Vec<(u32, u32)> {
        summary_of(&CSharpFrontend, ("A.cs", AnalysisLanguage::CSharp), SOURCE, measure)
    }

    #[test]
    fn complexity_counts_decisions_and_leaves_lambdas_and_local_functions_to_themselves() {
        // constructor 2, getter 2, setter 1, expression-bodied getter 1, operator 2,
        // Risky 1 + if while for catch 2 switch labels = 7, lambda 2, local function 2.
        assert_eq!(summary(), [(2, 2), (3, 2), (3, 1), (4, 1), (5, 2), (6, 7), (12, 2), (13, 2)]);
    }

    #[test]
    fn the_measure_keys_are_the_ones_of_the_csharp_complexity_rule() {
        let rules = include_str!("../../../../../crates/ward-lang-csharp/resources/rules/dotnet-style.toml");
        let keys = format!("nested=local_function_declaration,lambda_expression,anonymous_method_expression; decisions={}", DECISIONS.join(","));
        assert!(rules.contains(&keys), "{keys}");
    }
}
