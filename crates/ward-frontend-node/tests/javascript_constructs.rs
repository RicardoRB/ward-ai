//! JavaScript and Flow shapes that tree-sitter did not read (#1168–#1171): each example parses
//! into the nodes that hold it, and a broken near variant still gives a syntax finding.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend_node::infrastructure::typescript::{JavaScriptFrontend, TypeScriptFrontend};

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

#[test]
fn a_flow_hook_declaration_is_a_function_named_after_hook() {
    let text = "// @flow\nexport default hook useFoo(bar: number) { return bar; }\n\
                export hook useItem(items) { return items; }\n\
                hook useLocal(x: number) { return x; }\n";
    let declarations = nodes("m.js", text, "functionDeclaration");
    let heads: Vec<(Vec<&str>, Option<&String>)> = declarations
        .iter()
        .map(|d| (child_kinds(d)[..2].to_vec(), d.children[0].fields.get("text")))
        .collect();
    let hook = "hook".to_string();
    let head = (vec!["Identifier", "identifier"], Some(&hook));
    assert_eq!(heads, [head.clone(), head.clone(), head]);
    let names: Vec<String> = declarations
        .iter()
        .filter_map(|d| d.children[1].children[0].fields.get("text").cloned())
        .collect();
    assert_eq!(names, ["useFoo", "useItem", "useLocal"]);
    let ordinary = "// @flow\nconst hook = (x) => x;\nhook(1);\n";
    assert!(nodes("m.js", ordinary, "functionDeclaration").is_empty());
    assert_eq!(texts("m.js", ordinary, "Identifier").iter().filter(|t| *t == "hook").count(), 2);
    rejected("m.js", "// @flow\nhook 1;\n");
}

#[test]
fn jsx_text_may_hold_a_long_decimal_character_reference() {
    let text = "export const A = () => <span>&#128276;</span>;\n\
                export const B = () => <span>&#1234567;</span>;\n";
    assert_eq!(texts("m.js", text, "JsxText"), ["&#128276;", "&#1234567;"]);
    assert_eq!(texts("m.jsx", text, "JsxText").len(), 2);
    assert_eq!(texts("m.tsx", text, "JsxText"), ["&#128276;", "&#1234567;"]);
    let others = "export const C = () => <span>&#12345; &#x1F514; &amp; &#; &#abc;</span>;\n";
    assert_eq!(texts("m.js", others, "JsxText"), ["&#12345; &#x1F514; &amp; &#; &#abc;"]);
    rejected("m.js", "export const A = () => <span>&#128276;</span;\n");
}

#[test]
fn a_jsx_attribute_value_may_end_in_an_ampersand() {
    let text = "export const A = () => <img data-attr=\"&\" />;\n\
                export const B = () => <img data-attr='&' />;\n\
                export const C = () => <img data-attr=\"x&\" />;\n\
                export const D = () => <img a=\"&x\" b=\"a & b\" c=\"&amp;\" />;\n";
    assert_eq!(
        texts("m.js", text, "JsxStringLiteral"),
        ["\"&\"", "'&'", "\"x&\"", "\"&x\"", "\"a & b\"", "\"&amp;\""]
    );
    assert_eq!(texts("m.tsx", text, "JsxStringLiteral").len(), 6);
    rejected("m.js", "export const A = () => <img data-attr=\"& />;\n");
}

#[test]
fn jsx_text_may_hold_a_raw_closing_angle_or_brace_in_javascript() {
    let text = "export const A = () => <p>a -> b</p>;\n\
                export const B = () => <p>{x} } y</p>;\n\
                export const C = () => <p>> and }</p>;\n";
    assert_eq!(texts("m.js", text, "JsxText"), ["a -> b", " } y", "> and }"]);
    assert_eq!(texts("m.jsx", text, "JsxText"), ["a -> b", " } y", "> and }"]);
    rejected("m.tsx", "export const A = () => <p>a -> b</p>;\n");
    rejected("m.tsx", "export const B = () => <p>a } b</p>;\n");
    rejected("m.js", "export const A = () => <p>a -> b</p;\n");
    rejected("m.js", "export const A = () => <p>a -> b;\n");
}

#[test]
fn jsx_strings_and_text_with_several_bare_ampersands_parse() {
    let rows = [
        "<div className=\"a?q=80&w=2070&auto=format&fit=crop\" />",
        "<div className=\"x&w=2&auto=format&fit=crop\" />",
        "<div className=\"&&&\" />",
        "<p>a&b&c&d</p>",
        "<div className=\"w=2070&auto=format&fit=crop\" />",
        "<div className=\"a&b&c&d\" />",
        "<div className=\"x&auto=format&fit=crop\" />",
        "<div className={`bg-[url('https://x.test/p?q=80&w=2070&auto=format&fit=crop')]`} />",
    ];
    for row in rows {
        for name in ["m.tsx", "m.jsx"] {
            assert_eq!(parse(name, &format!("{row}\n")).1, 0, "syntax finding in {name}: {row}");
            assert_eq!(parse(name, &format!("export const A = () => {row};\n")).1, 0, "syntax finding in {name}: {row}");
        }
    }
    assert_eq!(texts("m.tsx", "<p>a&b&c&d</p>\n", "JsxText"), ["a&b&c&d"]);
    assert_eq!(texts("m.jsx", "<div className=\"&&&\" />\n", "JsxStringLiteral"), ["\"&&&\""]);
}

#[test]
fn jsx_character_references_stay_one_reference_beside_bare_ampersands() {
    let text = "<p title=\"&amp;&#38;&#x26;&w=1\">&amp;&#38;&#x26;&w=1</p>\n";
    for name in ["m.tsx", "m.jsx"] {
        assert_eq!(texts(name, text, "JsxText"), ["&amp;&#38;&#x26;&w=1"]);
        assert_eq!(texts(name, text, "JsxStringLiteral"), ["\"&amp;&#38;&#x26;&w=1\""]);
        rejected(name, "export const A = () => <p className=\"a&w=1&b=2\">a&b&c\n");
        rejected(name, "export const A = () => <div className=\"x&w=2&fit=crop\" ;\n");
    }
}

#[test]
fn the_semicolon_after_a_class_field_ends_the_field_and_is_no_empty_statement() {
    let text = "class Pointer { mouse = { click: () => {} }; x = 1; static y = () => {}; m() {} ; }\n";
    assert_eq!(nodes("a.js", text, "emptyStatement_").len(), 1, "only the `;` after the method is empty");
    let elements = nodes("a.js", text, "classElement");
    let fields: Vec<&SyntaxNode> = elements.iter().filter(|e| e.children.iter().any(|c| c.kind == "fieldDefinition")).collect();
    assert_eq!(fields.len(), 3);
    assert!(fields.iter().all(|e| e.children.last().is_some_and(|c| c.kind == "';'")), "the `;` closes each field");
    let doubled = "class A { x = 1;; }\n";
    assert_eq!(nodes("a.js", doubled, "emptyStatement_").len(), 1, "a second `;` stays empty");
}

#[test]
fn a_leading_dot_number_is_one_decimal_literal() {
    for (text, literal) in [("const a = .5;\n", ".5"), ("const a = -.045;\n", ".045"), ("const a = .5e3;\n", ".5e3"), ("const a = 1e-3;\n", "1e-3")] {
        let (tree, findings) = parse("a.js", text);
        assert_eq!(findings, 0, "{text}");
        let mut found = Vec::new();
        collect(&tree, "numericLiteral", &mut found);
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].children.len(), 1, "{text}");
        assert_eq!(found[0].children[0].kind, "DecimalLiteral", "{text}");
        assert_eq!(found[0].children[0].fields.get("text").map(String::as_str), Some(literal), "{text}");
    }
}
