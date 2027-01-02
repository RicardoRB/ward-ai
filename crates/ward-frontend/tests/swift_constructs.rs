//! Swift 6 constructs the grammar of 0.12.4 did not read (#1095–#1106): each example parses into
//! the rules that hold it, and a broken near variant still gives a syntax finding.

#[path = "../../ward-frontend-core/tests/support/dump.rs"]
mod common;

use common::dump;
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;
use ward_frontend::infrastructure::swift::SwiftFrontend;

fn parse(text: &str) -> (SyntaxNode, usize) {
    let unit = SourceUnit::new("m.swift", AnalysisLanguage::Swift, text).unwrap();
    let parsed = SwiftFrontend.parse(&unit);
    (parsed.tree, parsed.diagnostics.len())
}

fn collect<'t>(node: &'t SyntaxNode, kind: &str, out: &mut Vec<&'t SyntaxNode>) {
    if node.kind == kind {
        out.push(node);
    }
    node.children.iter().for_each(|child| collect(child, kind, out));
}

fn child_kinds(node: &SyntaxNode) -> Vec<&str> {
    node.children.iter().map(|child| child.kind.as_str()).filter(|kind| *kind != "comment").collect()
}

/// The child kinds of every `kind` node of the tree of `text`, which must parse.
fn shapes(text: &str, kind: &str) -> Vec<Vec<String>> {
    let (tree, findings) = parse(text);
    let mut printed = String::new();
    dump(&tree, 0, &mut printed);
    assert_eq!(findings, 0, "syntax finding in:\n{text}");
    let mut nodes = Vec::new();
    collect(&tree, kind, &mut nodes);
    assert!(!nodes.is_empty(), "no {kind} in:\n{printed}");
    nodes.iter().map(|node| child_kinds(node).into_iter().map(String::from).collect()).collect()
}

fn texts(text: &str, kind: &str) -> Vec<String> {
    let (tree, _) = parse(text);
    let mut nodes = Vec::new();
    collect(&tree, kind, &mut nodes);
    nodes.iter().filter_map(|node| node.fields.get("text").cloned()).collect()
}

fn rejected(text: &str) {
    assert_eq!(parse(text).1, 1, "no syntax finding in:\n{text}");
}

#[test]
fn read_and_modify_accessors_yield_their_value() {
    let text = "struct Box<W> {\n  var wrapped: W\n  var boxed: W {\n    _read { yield self.wrapped }\n    _modify { yield &self.wrapped }\n  }\n}\n";
    assert_eq!(shapes(text, "coroutine_accessor_clause"), [["Identifier", "code_block"]; 2]);
    assert_eq!(shapes(text, "yield_statement"), [["Identifier", "expression"]; 2]);
    assert_eq!(shapes(text, "getter_setter_block"), [["'{'", "accessor_clause", "accessor_clause", "'}'"]]);
    rejected("struct B {\n  var b: W {\n    _read { yield self. }\n  }\n}\n");
}

#[test]
fn attributes_may_sit_in_a_conditional_compilation_block() {
    let text = "struct W {\n  #if DEBUG\n    @available(*, deprecated, renamed: \"other\")\n  #else\n    @available(*, deprecated, renamed: \"another\")\n  #endif\n  func old() {}\n}\n";
    assert_eq!(
        shapes(text, "conditional_attributes"),
        [[
            "if_directive",
            "compilation_condition",
            "attributes",
            "conditional_attributes_else",
            "endif_directive"
        ]]
    );
    assert_eq!(shapes(text, "function_head"), [["attributes", "'func'"]]);
    rejected("struct W {\n  #if DEBUG\n    @available(*, deprecated)\n  #endif\n}\n");
}

#[test]
fn a_protocol_may_be_marked_rethrows() {
    let text = "@rethrows\nprivate protocol Mechanism {\n  func fail() throws\n}\n";
    assert_eq!(shapes(text, "attribute_name"), [["'rethrows'"]]);
    rejected("@\nprivate protocol M {}\n");
}

#[test]
fn a_name_may_contain_a_dollar_sign() {
    let text = "struct Reg {\n  var _$id: Int = 0\n  mutating func _$willModify() { self._$id += 1 }\n}\n";
    assert_eq!(shapes(text, "function_name"), [["declaration_identifier"]]);
    assert_eq!(texts(text, "Identifier"), ["Reg", "_$id", "Int", "_$willModify", "_$id"]);
    let macro_text = "@attached(peer, names: prefixed(`$`))\npublic macro Marker() = #externalMacro(module: \"Macros\", type: \"MarkerMacro\")\n";
    assert_eq!(shapes(macro_text, "macro_declaration").len(), 1);
    assert!(texts(macro_text, "Identifier").contains(&"`$`".to_string()));
    rejected("var a = `b\n");
}

#[test]
fn a_generic_typealias_may_have_a_where_clause() {
    let text = "public typealias ActionOf<R: Sequence> = Array<R.Element>\nwhere R.Element: Hashable\n";
    let shape = &shapes(text, "typealias_declaration")[0];
    assert_eq!(shape.last().map(String::as_str), Some("generic_where_clause"));
    rejected("typealias A<R> = Array<R>\nwhere\n}\n");
}

#[test]
fn a_trailing_closure_may_have_a_keyword_label() {
    let text = "func run(_ body: () async throws -> Void, catch handler: (Error, Int) async -> Void) {}\nfunc go() {\n  run {\n    throw CancellationError()\n  } catch: { _, send in\n    await send(1)\n  }\n}\n";
    assert_eq!(
        shapes(text, "labeled_trailing_closure"),
        [["label_identifier", "':'", "closure_expression"]]
    );
    rejected("func g() {\n  run { } catch:\n}\n");
}

#[test]
fn an_implicit_member_may_be_named_by_a_keyword() {
    let text = "enum Token {\n  case keyword(Kw)\n}\nenum Kw { case `let`, `var` }\nfunc isLet(_ t: Token) -> Bool {\n  return t == .keyword(.let)\n}\n";
    let members = shapes(text, "implicit_member_expression");
    assert!(members.contains(&vec!["'.'".to_string(), "'let'".to_string()]), "{members:?}");
    rejected("let x = t == .keyword(.)\n");
}

#[test]
fn a_key_path_may_start_with_a_labeled_subscript() {
    let text = "struct Dict { subscript(id id: Int) -> Int? { nil } }\nfunc scope<R, V>(_ r: R, _ p: KeyPath<R, V>) {}\nfunc h(d: Dict) { scope(d, \\.[id: 1]) }\n";
    assert_eq!(shapes(text, "key_path_component"), [["'.'", "key_path_postfix"]]);
    assert_eq!(shapes(text, "key_path_postfix"), [["'['", "function_call_argument_list", "']'"]]);
    rejected("let p = \\.[id: 1\n");
}

#[test]
fn an_associated_value_may_have_a_default() {
    let text = "enum Dest {\n  case feature(Int = 3)\n  case other(String = \"x\", flag: Bool = false)\n}\n";
    assert_eq!(
        shapes(text, "tuple_type_element"),
        [
            vec!["type_", "default_argument_clause"],
            vec!["type_", "default_argument_clause"],
            vec!["element_name", "type_annotation", "default_argument_clause"],
        ]
    );
    rejected("enum D {\n  case feature(Int = )\n}\n");
}

#[test]
fn a_case_pattern_may_bind_a_labeled_value() {
    let text = "enum Act { case del(atOffsets: [Int]) }\nfunc f(_ a: Act) {\n  switch a {\n  case .del(atOffsets: let indices):\n    _ = indices\n  }\n}\n";
    assert_eq!(shapes(text, "tuple_pattern_element"), [["label_identifier", "':'", "pattern"]]);
    rejected("func f(_ a: A) {\n  switch a {\n  case .del(atOffsets: let):\n    break\n  }\n}\n");
}

#[test]
fn an_existential_type_may_be_parenthesized_in_an_expression() {
    let text = "protocol Named {}\nlet t = (any Named).self\n";
    assert_eq!(
        shapes(text, "parenthesized_expression"),
        [["'('", "contextual_keyword", "type_", "')'"]]
    );
    rejected("let t = (any Named.self\n");
}

#[test]
fn a_generic_parameter_may_be_constrained_to_any() {
    let text = "protocol Item { associatedtype Value }\nfinal class Source {\n  public final func prepend<\n    Cell: Item,\n    Value: Any\n  >\n  (value: Value, cellClass _: Cell.Type, section: Int) -> Int\n    where\n    Cell.Value == Value {\n    return section\n  }\n}\n";
    assert_eq!(
        shapes(text, "generic_parameter"),
        [vec!["type_name", "':'", "type_identifier"], vec!["type_name", "':'", "'Any'"]]
    );
    rejected("func prepend<Cell: Item(x: Int) {}\n");
}

#[test]
fn a_subscript_label_may_start_with_an_underscore() {
    let text = "struct Store2 {\n  subscript(_case path: Int) -> Int? { nil }\n  func get(path: Int) -> Int? {\n    return self[_case: path]\n  }\n}\n";
    assert_eq!(texts(text, "Identifier").iter().filter(|t| *t == "_case").count(), 2);
    assert_eq!(shapes(text, "function_call_argument"), [["label_identifier", "':'", "expression"]]);
    rejected("struct S {\n  func get(path: Int) -> Int? {\n    return self[_case: path\n  }\n}\n");
}

#[test]
fn a_macro_may_have_a_where_clause_after_its_expansion() {
    let text = "protocol ViewAction {}\nprotocol Reducer { associatedtype Action }\n@attached(extension)\npublic macro ViewAction<R: Reducer>(for: R.Type) =\n  #externalMacro(module: \"Macros\", type: \"ViewActionMacro\") where R.Action: ViewAction\n";
    let shape = &shapes(text, "macro_declaration")[0];
    assert_eq!(shape.last().map(String::as_str), Some("generic_where_clause"));
    rejected("public macro M<R>(for: R.Type) =\n  #externalMacro(module: \"M\", type: \"M\") where\n");
}

#[test]
fn an_initializer_may_be_async_without_throws() {
    let text = "enum Outcome<S> {\n  case success(S)\n  case failure(any Error)\n\n  init(catching body: @Sendable () async throws -> S) async {\n    do {\n      self = .success(try await body())\n    } catch {\n      self = .failure(error)\n    }\n  }\n  init(fast: Int) async throws { self = .failure(CancellationError()) }\n}\n";
    assert_eq!(
        shapes(text, "initializer_declaration"),
        [
            vec!["initializer_head", "parameter_clause", "'async'", "initializer_body"],
            vec!["initializer_head", "parameter_clause", "'async'", "throws_clause", "initializer_body"],
        ]
    );
    rejected("enum O {\n  case a\n  init(x: Int) async {\n    do {\n      self = .a\n  }\n}\n");
}

#[test]
fn a_freestanding_macro_with_attributes_is_a_declaration_at_top_level_and_in_a_type() {
    let text = "let x = 1\n@available(iOS 17, *)\n#Preview(\"A\") {\n    V()\n}\nstruct S {\n    @available(iOS 17, *)\n    #Preview(\"B\") {\n        V()\n    }\n}\n";
    let found = shapes(text, "freestanding_macro_declaration");
    assert_eq!(found.len(), 2);
    assert!(found.iter().all(|kinds| kinds.contains(&"attributes".to_owned())));
    assert_eq!(parse("@available(iOS 17, *)\n#Preview {\n").1, 1);
}
