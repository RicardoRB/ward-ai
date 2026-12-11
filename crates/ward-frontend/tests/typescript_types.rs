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
