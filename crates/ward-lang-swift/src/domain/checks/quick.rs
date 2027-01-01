//! `swift-quick-discouraged-call`: a call or object creation directly in the body of a Quick
//! `describe`, `context` or `sharedExamples` closure, which runs while the examples are collected.
use super::trees::{compact, child, descendants, has_token, leaves, token};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const GROUPS: &[&str] = &["describe", "context", "sharedExamples", "fdescribe", "xdescribe", "fcontext", "xcontext"];
const ALLOWED: &[&str] = &[
    "it", "fit", "xit", "pending", "beforeEach", "afterEach", "justBeforeEach", "aroundEach", "beforeSuite", "afterSuite", "itBehavesLike", "fitBehavesLike", "xitBehavesLike",
    "describe", "context", "fdescribe", "xdescribe", "fcontext", "xcontext", "sharedExamples",
];

/// The statements of a Quick group closure that call something outside an example or a hook. A file
/// that does not import Quick is left alone.
#[must_use]
pub fn quick_discouraged_call(root: &SyntaxNode) -> Vec<Span> {
    if !descendants(root, "import_declaration").into_iter().any(|import| has_token(import, "Quick")) {
        return Vec::new();
    }
    let mut found = Vec::new();
    for call in descendants(root, "postfix_expression") {
        let Some(closure) = child(call, "trailing_closure").and_then(|t| child(t, "closure_expression")) else { continue };
        if callee(call).is_some_and(|name| GROUPS.contains(&name)) {
            check_statements(closure, &mut found);
        }
    }
    found
}

fn check_statements(closure: &SyntaxNode, found: &mut Vec<Span>) {
    for statement in statements(closure) {
        match generator(statement) {
            Some(body) => check_statements(body, found),
            None => found.extend(discouraged(statement).then_some(statement.span)),
        }
    }
}

/// The closure of a `forEach` that declares examples or groups, which is read as the group is.
fn generator(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let call = descendants(child(statement, "expression")?, "postfix_expression").into_iter().next()?;
    if leaves(call.children.first()?).last().copied().and_then(token) != Some("forEach") {
        return None;
    }
    let closure = descendants(call, "closure_expression").into_iter().next()?;
    declares_examples(closure).then_some(closure)
}

fn declares_examples(closure: &SyntaxNode) -> bool {
    descendants(closure, "postfix_expression")
        .into_iter()
        .filter_map(callee)
        .any(|name| GROUPS.contains(&name) || matches!(name, "it" | "fit" | "xit" | "itBehavesLike"))
}

/// The name of the function a call expression names, for a plain `name(...)` or `name { }`.
fn callee(call: &SyntaxNode) -> Option<&str> {
    let mut node = call;
    while node.kind == "postfix_expression" {
        node = node.children.first()?;
    }
    (node.kind == "primary_expression" && leaves(node).len() == 1).then(|| leaves(node).first().copied().and_then(token))?
}

fn statements(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for part in &node.children {
        match part.kind.as_str() {
            "statement" => found.push(part),
            "statements" | "statements_impl" => found.extend(statements(part)),
            _ => {}
        }
    }
    found
}

const FOCUSED: [&str; 3] = ["fit", "fdescribe", "fcontext"];

/// `swift-quick-discouraged-focused-test`: `fit("…") { }` and its group forms, unless a function of
/// the file with that name is visible from the call: that one is not Quick's.
#[must_use]
pub fn quick_focused_test(root: &SyntaxNode) -> Vec<Span> {
    let found: Vec<(&str, Span)> = descendants(root, "postfix_expression").into_iter().filter_map(focused_call).collect();
    if found.is_empty() {
        return Vec::new();
    }
    let mut own = Own::default();
    own.read(root, root.span, None);
    found.into_iter().filter(|(name, call)| !own.sees(call, name)).map(|(_, span)| span).collect()
}

/// Where a call of a name of the file's own can stand.
#[derive(Default)]
struct Own {
    /// Each function with the block or type body that declares it, and the type of that body.
    functions: Vec<(String, Span, Option<String>)>,
    /// Each type body of the file with its name and what the type inherits.
    types: Vec<(Span, String, Vec<String>)>,
}

impl Own {
    fn read(&mut self, node: &SyntaxNode, scope: Span, type_: Option<&str>) {
        let kind = node.kind.as_str();
        if kind == "function_declaration"
            && let Some(name) = child(node, "function_name")
        {
            self.functions.push((compact(name), scope, type_.map(str::to_owned)));
        }
        let name = TYPES.contains(&kind).then(|| declared_name(node));
        if let Some(name) = &name {
            self.types.push((node.span, name.clone(), inherited(node).map(str::to_owned).collect()));
        }
        let (scope, type_) = match &name {
            Some(name) => (node.span, Some(name.as_str())),
            None if matches!(kind, "code_block" | "closure_expression" | "switch_case") => (node.span, None),
            None => (scope, type_),
        };
        node.children.iter().for_each(|child| self.read(child, scope, type_));
    }

    /// Whether a bare `name` at `call` can mean a function of the file: one of a block or type
    /// around the call, or a member of that type or of what it inherits, declared elsewhere.
    fn sees(&self, call: &Span, name: &str) -> bool {
        let covers = |outer: &Span| outer.start_offset() <= call.start_offset() && call.end_offset() <= outer.end_offset();
        let mut around: Vec<&str> = self.types.iter().filter(|(span, ..)| covers(span)).map(|(_, name, _)| name.as_str()).collect();
        let mut next = 0;
        while next < around.len() {
            for (_, declared, parents) in &self.types {
                if declared == around[next] {
                    let new: Vec<&str> = parents.iter().map(String::as_str).filter(|parent| !around.contains(parent)).collect();
                    around.extend(new);
                }
            }
            next += 1;
        }
        self.functions
            .iter()
            .any(|(declared, scope, type_)| declared == name && (covers(scope) || type_.as_deref().is_some_and(|type_| around.contains(&type_))))
    }
}

const TYPES: [&str; 6] = ["class_declaration", "struct_declaration", "actor_declaration", "extension_declaration", "union_style_enum", "raw_value_style_enum"];

/// A focused call with a trailing closure whose first argument, the description, has no label.
fn focused_call(node: &SyntaxNode) -> Option<(&str, Span)> {
    let [call, closure] = node.children.as_slice() else { return None };
    let [name, clause] = call.children.as_slice() else { return None };
    if closure.kind != "trailing_closure" || clause.kind != "function_call_argument_clause" {
        return None;
    }
    let name = leaves(name).first().copied().and_then(token).filter(|name| FOCUSED.contains(name))?;
    let list = child(clause, "function_call_argument_list").unwrap_or(clause);
    let labelled = child(list, "function_call_argument").is_some_and(|first| has_token(first, ":") && child(first, "label_identifier").is_some());
    (!labelled).then_some((name, node.span))
}

const TYPE_DECLARATIONS: [&str; 2] = ["class_declaration", "extension_declaration"];

/// `swift-empty-xctest-method`: an empty `func test…()` in a class that its names, or a class of the
/// file that it inherits, show to be a test class.
#[must_use]
pub fn empty_test_method(root: &SyntaxNode) -> Vec<Span> {
    let types: Vec<&SyntaxNode> = TYPE_DECLARATIONS.iter().flat_map(|kind| descendants(root, kind)).collect();
    let tests = test_classes(&types);
    let mut found = Vec::new();
    for type_ in types {
        if is_test(type_, &tests) {
            empty_tests(type_, &mut found);
        }
    }
    found.sort_by_key(|span| span.start_offset());
    found
}

fn declared_name(type_: &SyntaxNode) -> String {
    child(type_, "class_name").or_else(|| child(type_, "type_identifier")).map(compact).unwrap_or_default()
}

fn inherited(type_: &SyntaxNode) -> impl Iterator<Item = &str> {
    child(type_, "type_inheritance_clause").into_iter().flat_map(leaves).filter_map(token)
}

fn ends_with_any(name: &str, endings: &[&str]) -> bool {
    endings.iter().any(|ending| name.ends_with(ending))
}

fn is_test(type_: &SyntaxNode, tests: &HashSet<String>) -> bool {
    let name = declared_name(type_);
    if type_.kind == "extension_declaration" {
        return ends_with_any(&name, &["Tests", "TestCase", "Spec"]) || tests.contains(&name);
    }
    tests.contains(&name)
}

/// The classes of the file that are test classes, those that inherit another of them included.
fn test_classes(types: &[&SyntaxNode]) -> HashSet<String> {
    const BASES: [&str; 4] = ["Test", "Tests", "TestCase", "Spec"];
    let classes: Vec<&&SyntaxNode> = types.iter().filter(|type_| type_.kind == "class_declaration").collect();
    let mut tests: HashSet<String> = classes
        .iter()
        .filter(|type_| {
            let mut parents = inherited(type_).peekable();
            let has_parent = parents.peek().is_some();
            parents.any(|parent| ends_with_any(parent, &BASES)) || has_parent && ends_with_any(&declared_name(type_), &BASES)
        })
        .map(|type_| declared_name(type_))
        .collect();
    loop {
        let more: Vec<String> = classes
            .iter()
            .filter(|type_| inherited(type_).any(|parent| tests.contains(parent)))
            .map(|type_| declared_name(type_))
            .filter(|name| !tests.contains(name))
            .collect();
        if more.is_empty() {
            return tests;
        }
        tests.extend(more);
    }
}

/// The empty `test…()` methods that the body of `type_` declares itself.
fn empty_tests(node: &SyntaxNode, found: &mut Vec<Span>) {
    for part in &node.children {
        if part.kind == "function_declaration" {
            found.extend(is_empty_test(part).then_some(part.span));
        } else if !matches!(part.kind.as_str(), "class_declaration" | "struct_declaration" | "extension_declaration") {
            empty_tests(part, found);
        }
    }
}

fn is_empty_test(function: &SyntaxNode) -> bool {
    let named = child(function, "function_name").is_some_and(|name| compact(name).starts_with("test"));
    let no_parameters = child(function, "function_signature").is_some_and(|signature| compact(signature) == "()");
    let empty = child(function, "function_body").is_some_and(|body| compact(body) == "{}");
    named && no_parameters && empty
}

fn discouraged(statement: &SyntaxNode) -> bool {
    if has_token(statement, "TestState") {
        return false;
    }
    let declaration = child(statement, "declaration");
    let expression = child(statement, "expression");
    match (declaration, expression) {
        (Some(declaration), _) => matches!(declaration.children.first().map(|d| d.kind.as_str()), Some("variable_declaration" | "constant_declaration")) && has_call(declaration),
        (_, Some(expression)) => has_call(expression) && !callee_allowed(expression),
        _ => false,
    }
}

fn callee_allowed(expression: &SyntaxNode) -> bool {
    descendants(expression, "postfix_expression").first().is_some_and(|call| callee(call).is_some_and(|name| ALLOWED.contains(&name)))
}

fn has_call(node: &SyntaxNode) -> bool {
    descendants(node, "function_call_argument_clause").into_iter().next().is_some() || descendants(node, "trailing_closure").into_iter().next().is_some()
}
