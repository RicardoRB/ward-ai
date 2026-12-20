//! TypeScript type syntax that tree-sitter-typescript 0.23 does not read (#1033): variance
//! modifiers on type parameters and generic call signatures that follow a member on a new line.

use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::typescript::TypeScriptFrontend;

fn parse(text: &str) -> (SyntaxNode, usize) {
    let unit = SourceUnit::new("m.ts", AnalysisLanguage::TypeScript, text).unwrap();
    let parsed = TypeScriptFrontend.parse(&unit);
    (parsed.tree, parsed.diagnostics.len())
}

fn collect<'t>(node: &'t SyntaxNode, kind: &str, out: &mut Vec<&'t SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children.iter().for_each(|child| collect(child, kind, out));
}

/// The number of `kind` nodes in the tree of `text`, which must parse.
fn count(text: &str, kind: &str) -> usize {
    let (tree, findings) = parse(text);
    assert_eq!(findings, 0, "syntax finding in:\n{text}");
    let mut found = Vec::new();
    collect(&tree, kind, &mut found);
    found.len()
}

#[test]
fn variance_modifiers_of_interfaces_classes_and_aliases_parse() {
    assert_eq!(count("interface Box<in out T> {}", "varianceModifier"), 2);
    assert_eq!(count("class Sink<in T> {}\nclass Source<out T> {}", "varianceModifier"), 2);
    assert_eq!(count("type Pair<out A, in B> = [A, B];", "varianceModifier"), 2);
    assert_eq!(count("interface W<in T = never, out U = unknown> {}", "varianceModifier"), 2);
}

#[test]
fn variance_modifiers_on_lines_of_their_own_and_after_comments_parse() {
    let text = "export interface Shape<\n  /** note: out of range */\n  out O = unknown,\n  in I = never,\n> extends Base<O> {}\n";
    assert_eq!(count(text, "varianceModifier"), 2);
}

#[test]
fn a_variance_word_in_an_expression_is_no_modifier() {
    let text = "const a = 1 < 2, b = 'in' in {};\ninterface K<T> {}\n";
    assert_eq!(count(text, "varianceModifier"), 0);
}

#[test]
fn generic_call_and_construct_signatures_parse() {
    assert_eq!(count("interface F { <T>(x: T): T }", "callSignature"), 1);
    assert_eq!(count("type X = { <T>(x: T): T; new <T>(x: T): Foo<T> };", "constructSignature"), 1);
}

#[test]
fn a_generic_call_signature_on_the_line_after_another_member_parses() {
    let text = "interface Get<E> {\n  <K extends keyof E['v']>(key: K): E['v'][K]\n  <K extends keyof M>(key: K): M[K]\n}\n";
    assert_eq!(count(text, "callSignature"), 2);
    let after_comment = "interface H {\n  (a: string): void\n  // second\n  <T>(a: T): T\n}\n";
    assert_eq!(count(after_comment, "callSignature"), 2);
}

#[test]
fn a_broken_generic_signature_still_gives_a_syntax_finding() {
    assert_eq!(parse("interface F {\n  (a: string): void\n  <T(a: T): T\n}\n").1, 1);
}

#[test]
fn an_import_type_with_member_access_parses_in_every_type_position() {
    let sources = [
        "interface Props { slots?: import('./b').Slot[] }\n",
        "const held: import('node:http').ServerResponse[] = [];\n",
        "let a: import('m').T;\n",
        "let a: import('m').T[];\n",
        "let a: import('m').T[][];\n",
        "let a: import('m').Box<string>;\n",
        "let a: import('m').Box<string>[];\n",
        "let a: import('m').ns.T;\n",
        "let a: import('m').ns.T[];\n",
        "let a: typeof import('m');\n",
        "let a: typeof import('m').x;\n",
        "let a: import('m');\n",
        "let a: import('m')[];\n",
        "let a: import('m').T | undefined;\n",
        "let a: Array<import('m').T[]>;\n",
        "function f(x: import('m').T[], y?: import('m').U[]): import('m').V[] { return []; }\n",
        "type A = import('m').T[];\n",
        "class C { p: import('m').T[] = []; q?: import('m').T[]; }\n",
        "interface I { m(x: import('m').T[]): import('m').U[]; readonly r: readonly import('m').T[] }\n",
        "let a: Promise<import('m').T[]>;\n",
    ];
    let failing: Vec<&str> = sources.into_iter().filter(|source| parse(source).1 != 0).collect();
    assert!(failing.is_empty(), "syntax findings in:\n{}", failing.join(""));
}

#[test]
fn an_import_type_with_an_array_suffix_keeps_its_import_type_node() {
    for source in [
        "let a: import('m').T[];\n",
        "let a: import('m').T[][];\n",
        "let a: import('m').ns.T[];\n",
        "let a: import('m').Box<string>[];\n",
        "let a: import('m')[];\n",
        "let a: Array<import('m').T[]>;\n",
    ] {
        assert_eq!(count(source, "importType"), 1, "{source}");
    }
}

#[test]
fn a_shorthand_ambient_module_takes_its_semicolon_as_its_end() {
    for text in ["declare module 'x';\n", "declare module 'a/*';\ninterface I {}\n", "declare module \"y\" ;\n"] {
        assert_eq!(count(text, "emptyStatement_"), 0, "{text}");
        assert_eq!(count(text, "eos"), 1, "{text}");
    }
    assert_eq!(count("declare module 'x';\n;\n", "emptyStatement_"), 1, "a second `;` stays empty");
    assert_eq!(count("declare module 'x' { }\n;\n", "emptyStatement_"), 1, "a module with a body takes no `;`");
}
