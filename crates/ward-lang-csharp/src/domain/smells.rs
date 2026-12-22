//! `flag-parameter-only-selects-branch`: a visible method with a `bool` parameter that its body uses only as the
//! test of an `if` or of a `?:` (alone or negated with `!`), when a call passes a
//! literal `true` or `false` for it. Such a parameter is a flag that makes the method do two jobs;
//! two methods named for what they do read better at the call site.
//!
//! A call in the same file is matched by name. A call in another file counts only when its receiver
//! resolves to the declaring type (see `flag_callers`). It is silent where it cannot tell:
//! - a method name declared more than once in the file (an overload) is skipped, because a call
//!   could be bound to either;
//! - private members, overrides, abstract and extern methods, extension methods, test methods and
//!   the methods of a test class are skipped;
//! - a parameter with `ref`, `out`, `in` or `params` is skipped;
//! - a parameter used in any other way (stored, returned, passed on, compared, combined with `&&`
//!   or `||`, named in `nameof`) is skipped, and so is a parameter never used;
//! - a call is matched by the name of the method and the position or the name of the argument, so
//!   it must pass a literal `true` or `false` there; constructors are not read.

use crate::domain::syntax::{child, children, name_text, sole_descendant, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of a conditional expression: the test, `?`, the value when true, `:` and the value when false.
const CONDITIONAL_PARTS: usize = 3;

/// The fewest children of a call: the callee, `(` and `)`.
const CALL_MIN_PARTS: usize = 3;

const VISIBLE: [&str; 3] = ["public", "protected", "internal"];
const NOT_CALLED_BY_NAME: [&str; 3] = ["override", "abstract", "extern"];
const TEST_ATTRIBUTES: [&str; 9] = [
    "Fact",
    "Theory",
    "Test",
    "TestCase",
    "TestCaseSource",
    "TestMethod",
    "DataTestMethod",
    "TestClass",
    "TestFixture",
];
const SKIPPED_PARAMETER_MODIFIERS: [&str; 5] = ["ref", "out", "in", "params", "this"];

/// A `bool` parameter of a visible method, with the positions a literal can reach it by.
pub(super) struct Candidate<'t> {
    pub(super) method: String,
    index: usize,
    count: usize,
    name: String,
    pub(super) node: &'t SyntaxNode,
    body: &'t SyntaxNode,
}

/// A literal `true` or `false` passed to a call.
pub(super) struct LiteralArgument<'t> {
    pub(super) method: String,
    position: Option<usize>,
    argument: Option<String>,
    arguments: usize,
    /// The nodes from the root of the file to the call, the call last.
    pub(super) path: Vec<&'t SyntaxNode>,
}

/// The flag parameters and literal calls of one file.
pub(super) struct FileFlags<'t> {
    pub(super) candidates: Vec<Candidate<'t>>,
    /// How often each method name is declared in the file.
    declared: HashMap<String, usize>,
    pub(super) calls: Vec<LiteralArgument<'t>>,
}

pub(super) fn file_flags(root: &SyntaxNode) -> FileFlags<'_> {
    let mut flags = FileFlags { candidates: Vec::new(), declared: HashMap::new(), calls: Vec::new() };
    collect_methods(root, false, &mut flags.candidates, &mut flags.declared);
    collect_calls(root, &mut Vec::new(), &mut flags.calls);
    flags
}

impl FileFlags<'_> {
    /// Whether a call of the same file passes a literal for `candidate`.
    pub(super) fn flags_itself(&self, candidate: &Candidate<'_>) -> bool {
        self.declared.get(&candidate.method) == Some(&1) && self.calls.iter().any(|call| passes_literal(call, candidate))
    }
}

pub(super) fn passes_literal(call: &LiteralArgument<'_>, candidate: &Candidate<'_>) -> bool {
    call.method == candidate.method
        && call.arguments <= candidate.count
        && (call.position == Some(candidate.index) || call.argument.as_deref() == Some(candidate.name.as_str()))
}

fn attribute_names(node: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    collect_attribute_names(node, &mut names);
    names
}

fn collect_attribute_names(node: &SyntaxNode, names: &mut Vec<String>) {
    if node.kind == "attribute_name" {
        let written = text(node);
        let last = written.rsplit('.').next().unwrap_or(&written);
        names.push(last.strip_suffix("Attribute").unwrap_or(last).to_owned());
        return;
    }
    node.children.iter().for_each(|c| collect_attribute_names(c, names));
}

fn is_test(attributes: Option<&SyntaxNode>) -> bool {
    attributes.is_some_and(|a| attribute_names(a).iter().any(|name| TEST_ATTRIBUTES.contains(&name.as_str())))
}

fn collect_methods<'t>(
    node: &'t SyntaxNode,
    in_test_class: bool,
    candidates: &mut Vec<Candidate<'t>>,
    declared: &mut HashMap<String, usize>,
) {
    let in_test_class = in_test_class || (node.kind == "type_declaration" && is_test(child(node, "attributes")));
    if matches!(node.kind.as_str(), "method_declaration" | "local_function_declaration") {
        let name = child(node, "member_name").or_else(|| child(node, "identifier")).map(text).unwrap_or_default();
        *declared.entry(name).or_default() += 1;
    }
    if node.kind == "member_declaration" && !in_test_class {
        candidates.extend(member_candidates(node));
    }
    for c in &node.children {
        collect_methods(c, in_test_class, candidates, declared);
    }
}

fn member_candidates(member: &SyntaxNode) -> Vec<Candidate<'_>> {
    let modifiers: Vec<String> = children(member, "modifier").map(text).collect();
    let visible = modifiers.iter().any(|m| VISIBLE.contains(&m.as_str()));
    let private = modifiers.iter().any(|m| m == "private");
    let skipped = modifiers.iter().any(|m| NOT_CALLED_BY_NAME.contains(&m.as_str()));
    let Some(method) = child(member, "member_body").and_then(|b| child(b, "method_declaration")) else {
        return Vec::new();
    };
    if !visible || private || skipped || is_test(child(member, "attributes")) {
        return Vec::new();
    }
    let (Some(parameters), Some(body)) = (child(method, "parameter_list"), child(method, "method_body")) else {
        return Vec::new();
    };
    let list: Vec<&SyntaxNode> = children(parameters, "parameter").collect();
    if list.iter().any(|p| children(p, "parameter_modifier").any(|m| text(m) == "this")) {
        return Vec::new();
    }
    let name = child(method, "member_name").map(text).unwrap_or_default();
    list.iter()
        .enumerate()
        .filter(|(_, p)| is_plain_bool(p))
        .map(|(index, p)| Candidate { method: name.clone(), index, count: list.len(), name: name_text(p), node: p, body })
        .filter(|c| only_branch_tests(c.body, &c.name))
        .collect()
}

fn is_plain_bool(parameter: &SyntaxNode) -> bool {
    let skipped = children(parameter, "parameter_modifier").any(|m| SKIPPED_PARAMETER_MODIFIERS.contains(&text(m).as_str()));
    let boolean = child(parameter, "type_").is_some_and(|t| matches!(text(t).as_str(), "bool" | "Boolean" | "System.Boolean"));
    boolean && !skipped
}

/// Whether `name` is used in `body`, and every use is the test of an `if` or a `?:`.
fn only_branch_tests(body: &SyntaxNode, name: &str) -> bool {
    let mut uses = Counter { name, count: 0, all_tests: true };
    uses.visit(body, &mut Vec::new());
    uses.count > 0 && uses.all_tests
}

struct Counter<'n> {
    name: &'n str,
    count: usize,
    all_tests: bool,
}

impl<'t> Counter<'_> {
    fn visit(&mut self, node: &'t SyntaxNode, path: &mut Vec<&'t SyntaxNode>) {
        if node.kind == "identifier" && text(node) == self.name {
            self.count += 1;
            self.all_tests &= is_branch_test(path);
            return;
        }
        path.push(node);
        for c in &node.children {
            self.visit(c, path);
        }
        path.pop();
    }
}

/// Whether the identifier, read through the nodes that only wrap it and through `!`, is the whole
/// condition of an `if` or of a `?:`. `path` holds the ancestors of the identifier, nearest last.
fn is_branch_test(path: &[&SyntaxNode]) -> bool {
    let Some(&simple) = path.last().filter(|p| p.kind == "simple_name" && p.children.len() == 1) else {
        return false;
    };
    let mut current = simple;
    for at in (0..path.len() - 1).rev() {
        let parent = path[at];
        if parent.kind == "boolean_expression" {
            return at > 0 && path[at - 1].kind == "if_statement";
        }
        if is_conditional_test(parent, current) {
            return true;
        }
        if parent.children.len() != 1 && !is_negation(parent) {
            return false;
        }
        current = parent;
    }
    false
}

fn is_negation(node: &SyntaxNode) -> bool {
    node.kind == "unary_expression" && node.children.len() == 2 && node.children[0].kind == "logical_negation_operator"
}

fn is_conditional_test(parent: &SyntaxNode, current: &SyntaxNode) -> bool {
    parent.children.len() >= CONDITIONAL_PARTS && parent.children[1].kind == "'?'" && std::ptr::eq(&parent.children[0], current)
}

fn collect_calls<'t>(node: &'t SyntaxNode, path: &mut Vec<&'t SyntaxNode>, found: &mut Vec<LiteralArgument<'t>>) {
    path.push(node);
    if let Some(name) = called_name(node) {
        let arguments: Vec<&SyntaxNode> = child(node, "argument_list").map(|l| children(l, "argument").collect()).unwrap_or_default();
        let mut position = 0;
        for argument in &arguments {
            let named = child(argument, "argument_name").map(name_text);
            let literal = child(argument, "argument_value").is_some_and(|v| sole_descendant(v, "boolean_literal").is_some());
            if literal {
                found.push(LiteralArgument {
                    method: name.clone(),
                    position: named.is_none().then_some(position),
                    argument: named.clone(),
                    arguments: arguments.len(),
                    path: path.clone(),
                });
            }
            if named.is_none() {
                position += 1;
            }
        }
    }
    node.children.iter().for_each(|c| collect_calls(c, path, found));
    path.pop();
}

/// The name a call invokes: `M(..)`, `this.M(..)`, `x.M(..)` or `M<T>(..)`.
fn called_name(node: &SyntaxNode) -> Option<String> {
    if node.kind != "primary_expression" || node.children.len() < CALL_MIN_PARTS || node.children[1].kind != "'('" {
        return None;
    }
    let callee = &node.children[0];
    if let Some(simple) = child(callee, "simple_name") {
        return child(simple, "identifier").map(text);
    }
    children(callee, "identifier").last().map(text)
}
