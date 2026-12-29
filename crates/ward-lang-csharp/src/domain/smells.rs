//! `flag-parameter-only-selects-branch`: a visible method with a `bool` parameter that its body uses only as the
//! test of an `if` or of a `?:` (alone or negated with `!`), when a call passes a
//! literal `true` or `false` for it. Such a parameter is a flag that makes the method do two jobs;
//! two methods named for what they do read better at the call site.
//!
//! A call in the same file is matched by name when the file declares that name once. Every other
//! call, in this file or another, counts only when its receiver resolves to the declaring type and no
//! other overload can take it (see `flag_callers`). It is silent where it cannot tell:
//! - private members, overrides, abstract and extern methods, extension methods, test methods and
//!   the methods of a test class are skipped;
//! - `protected Dispose(bool)` and `DisposeAsync(bool)` of the dispose pattern are skipped;
//! - a parameter with `ref`, `out`, `in` or `params` is skipped;
//! - a parameter used in any other way (stored, returned, passed on, compared, named in `nameof`,
//!   or `&&`/`||` outside a condition) is skipped, and so is a parameter never used;
//! - a call is matched by the name of the method and the position or the name of the argument, so
//!   it must pass a literal `true` or `false` there.

use crate::domain::syntax::{child, children, name_text, sole_descendant, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The children of a conditional expression: the test, `?`, the value when true, `:` and the value when false.
const CONDITIONAL_PARTS: usize = 3;

/// The types a written parameter cannot take a `bool` as.
const NEVER_BOOL: [&str; 17] = [
    "string", "char", "byte", "sbyte", "short", "ushort", "int", "uint", "long", "ulong", "float", "double", "decimal",
    "nint", "nuint", "CancellationToken", "StringComparison",
];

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

/// A parameter as a call sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parameter {
    pub(super) name: String,
    pub(super) optional: bool,
    pub(super) variadic: bool,
    /// Whether its written type can take a `bool`.
    pub(super) takes_bool: bool,
}

pub(super) fn parameters(list: &SyntaxNode) -> Vec<Parameter> {
    children(list, "parameter").map(parameter).collect()
}

fn parameter(node: &SyntaxNode) -> Parameter {
    let variadic = children(node, "parameter_modifier").any(|m| text(m) == "params");
    let written = child(node, "type_").map(text).unwrap_or_default();
    Parameter { name: name_text(node), optional: child(node, "default_argument").is_some(), variadic, takes_bool: can_take_bool(&written, variadic) }
}

fn can_take_bool(written: &str, variadic: bool) -> bool {
    let written = written.trim_end_matches('?');
    let element = if variadic { written.trim_end_matches("[]") } else { written };
    !element.ends_with(']') && !NEVER_BOOL.contains(&element)
}

/// Where a literal is among the arguments of its call.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Arguments {
    /// The position of an argument with no name.
    pub(super) position: Option<usize>,
    /// The name of a named argument.
    pub(super) name: Option<String>,
    /// How many arguments the call passes.
    pub(super) count: usize,
}

/// Whether an overload with `parameters` can take the literal call.
pub(super) fn takes(parameters: &[Parameter], call: &Arguments) -> bool {
    let required = parameters.iter().filter(|p| !p.optional && !p.variadic).count();
    let variadic = parameters.last().filter(|p| p.variadic);
    if call.count < required || (call.count > parameters.len() && variadic.is_none()) {
        return false;
    }
    let target = match (&call.name, call.position) {
        (Some(name), _) => parameters.iter().find(|p| p.name == *name),
        (None, Some(position)) => parameters.get(position).or(variadic),
        (None, None) => None,
    };
    target.is_some_and(|p| p.takes_bool)
}

/// A `bool` parameter of a visible method, with the positions a literal can reach it by.
pub(super) struct Candidate<'t> {
    pub(super) method: String,
    pub(super) constructor: bool,
    pub(super) index: usize,
    count: usize,
    pub(super) name: String,
    pub(super) node: &'t SyntaxNode,
    body: &'t SyntaxNode,
}

/// A literal `true` or `false` passed to a call.
pub(super) struct LiteralArgument<'t> {
    /// The method; for a constructor the written type, `this` or `base`.
    pub(super) method: String,
    pub(super) constructor: bool,
    pub(super) arguments: Arguments,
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
        !candidate.constructor && self.declared.get(&candidate.method) == Some(&1) && self.calls.iter().any(|call| passes_literal(call, candidate))
    }
}

pub(super) fn passes_literal(call: &LiteralArgument<'_>, candidate: &Candidate<'_>) -> bool {
    !call.constructor && call.method == candidate.method && call.arguments.count <= candidate.count && reaches(&call.arguments, candidate.index, &candidate.name)
}

/// Whether the literal of `call` is at the parameter at `index` named `name`.
pub(super) fn reaches(call: &Arguments, index: usize, name: &str) -> bool {
    call.position == Some(index) || call.name.as_deref() == Some(name)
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
    let Some((method, constructor)) = callable(member) else { return Vec::new() };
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
    let name = if constructor { name_text(method) } else { child(method, "member_name").map(text).unwrap_or_default() };
    if is_dispose_pattern(&name, &modifiers, list.len()) {
        return Vec::new();
    }
    list.iter()
        .enumerate()
        .filter(|(_, p)| is_plain_bool(p))
        .map(|(index, p)| Candidate { method: name.clone(), constructor, index, count: list.len(), name: name_text(p), node: p, body })
        .filter(|c| only_branch_tests(c.body, &c.name))
        .collect()
}

/// The method or constructor a member declares, and whether it is a constructor.
pub(super) fn callable(member: &SyntaxNode) -> Option<(&SyntaxNode, bool)> {
    let body = child(member, "member_body")?;
    child(body, "method_declaration").map(|m| (m, false)).or_else(|| child(body, "constructor_declaration").map(|c| (c, true)))
}

/// `protected virtual void Dispose(bool disposing)`: the flag is the .NET dispose pattern's.
fn is_dispose_pattern(name: &str, modifiers: &[String], parameters: usize) -> bool {
    matches!(name, "Dispose" | "DisposeAsync") && parameters == 1 && modifiers.iter().any(|m| m == "protected")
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
        if parent.children.len() != 1 && !is_negation(parent) && !is_logical_part(parent) {
            return false;
        }
        current = parent;
    }
    false
}

fn is_negation(node: &SyntaxNode) -> bool {
    node.kind == "unary_expression" && node.children.len() == 2 && node.children[0].kind == "logical_negation_operator"
}

/// Whether `node` joins two conditions with `&&` or `||`, or only puts one in parentheses.
fn is_logical_part(node: &SyntaxNode) -> bool {
    node.kind == "parenthesized_expression" || node.kind == "operator_expression" && node.children.get(1).is_some_and(|op| matches!(text(op).as_str(), "&&" | "||"))
}

fn is_conditional_test(parent: &SyntaxNode, current: &SyntaxNode) -> bool {
    parent.children.len() >= CONDITIONAL_PARTS && parent.children[1].kind == "'?'" && std::ptr::eq(&parent.children[0], current)
}

fn collect_calls<'t>(node: &'t SyntaxNode, path: &mut Vec<&'t SyntaxNode>, found: &mut Vec<LiteralArgument<'t>>) {
    path.push(node);
    if let Some((method, constructor, list)) = called(node) {
        literal_arguments(list, &method, constructor, path, found);
    }
    node.children.iter().for_each(|c| collect_calls(c, path, found));
    path.pop();
}

fn literal_arguments<'t>(list: &SyntaxNode, method: &str, constructor: bool, path: &[&'t SyntaxNode], found: &mut Vec<LiteralArgument<'t>>) {
    let arguments: Vec<&SyntaxNode> = children(list, "argument").collect();
    let mut position = 0;
    for argument in &arguments {
        let named = child(argument, "argument_name").map(name_text);
        if child(argument, "argument_value").is_some_and(|v| sole_descendant(v, "boolean_literal").is_some()) {
            found.push(LiteralArgument {
                method: method.to_owned(),
                constructor,
                arguments: Arguments { position: named.is_none().then_some(position), name: named.clone(), count: arguments.len() },
                path: path.to_vec(),
            });
        }
        if named.is_none() {
            position += 1;
        }
    }
}

/// What `node` calls with an argument list: a method by name, or a constructor by the type written
/// after `new` (empty for `new(..)`), `this` or `base`.
fn called(node: &SyntaxNode) -> Option<(String, bool, &SyntaxNode)> {
    let list = || child(node, "argument_list");
    match node.kind.as_str() {
        "object_creation_expression" => Some((child(node, "type_").map(text).unwrap_or_default(), true, list()?)),
        "class_base" => Some(("base".to_owned(), true, child(node.children.last()?, "argument_list").or_else(list)?)),
        "constructor_initializer" => Some((node.children.get(1).map(text)?, true, list()?)),
        "primary_expression" => match node.children.as_slice() {
            [_, question, _, name, access, ..] if text(question) == "?" => Some((text(name), false, child(access, "argument_list")?)),
            _ => Some((called_name(node)?, false, list()?)),
        },
        _ => None,
    }
}

/// The name a call invokes: `M(..)`, `this.M(..)`, `x.M(..)` or `M<T>(..)`.
fn called_name(node: &SyntaxNode) -> Option<String> {
    if node.children.len() < CALL_MIN_PARTS || node.children[1].kind != "'('" {
        return None;
    }
    let callee = &node.children[0];
    if let Some(simple) = child(callee, "simple_name") {
        return child(simple, "identifier").map(text);
    }
    children(callee, "identifier").last().map(text)
}
