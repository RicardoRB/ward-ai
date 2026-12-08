//! JavaScript and Flow shapes that tree-sitter did not read (#1168–#1171): each example parses
//! into the nodes that hold it, and a broken near variant still gives a syntax finding.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

fn parse(name: &str, text: &str) -> (SyntaxNode, usize) {
    let typescript = name.ends_with(".tsx");
    let language = if typescript { AnalysisLanguage::TypeScript } else { AnalysisLanguage::JavaScript };
    let unit = SourceUnit::new(name, language, text).unwrap();
    let parsed = if typescript { TypeScriptFrontend.parse(&unit) } else { JavaScriptFrontend.parse(&unit) };
    (parsed.tree, parsed.diagnostics.len())
}

fn collect<'t>(node: &'t SyntaxNode, kind: &str, out: &mut Vec<&'t SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children.iter().for_each(|child| collect(child, kind, out));
}

/// The `kind` nodes of the tree of `text`, which must parse.
fn nodes(name: &str, text: &str, kind: &str) -> Vec<SyntaxNode> {
    let (tree, findings) = parse(name, text);
    assert_eq!(findings, 0, "syntax finding in:\n{text}");
    let mut found = Vec::new();
    collect(&tree, kind, &mut found);
    found.into_iter().cloned().collect()
}

/// The texts of the `kind` tokens of the tree of `text`, which must parse.
fn texts(name: &str, text: &str, kind: &str) -> Vec<String> {
    nodes(name, text, kind)
        .iter()
        .filter_map(|node| node.fields.get("text").cloned())
        .collect()
}

fn child_kinds(node: &SyntaxNode) -> Vec<&str> {
    node.children.iter().map(|child| child.kind.as_str()).collect()
}

fn rejected(name: &str, text: &str) {
    assert_eq!(parse(name, text).1, 1, "no syntax finding in:\n{text}");
}

#[test]
fn a_flow_this_parameter_is_not_a_parameter() {
    let text = "// @flow\nfunction bind(this: Foo, x: number): number { return x; }\n\
                const f = function (this: Element) { return 1; };\n\
                function g(this: mixed, a: number, b: number) { return a + b; }\n";
    let declarations = nodes("m.js", text, "functionDeclaration");
    let parameters: Vec<usize> = declarations
        .iter()
        .map(|declaration| {
            let mut args = Vec::new();
            collect(declaration, "formalParameterArg", &mut args);
            args.len()
        })
        .collect();
    assert_eq!(parameters, [1, 2]);
    assert_eq!(nodes("m.js", text, "formalParameterArg").len(), 3);
    assert!(!texts("m.js", text, "'this'").contains(&"this".to_string()));
    rejected("m.js", "function f(this, x) {}\n");
}
