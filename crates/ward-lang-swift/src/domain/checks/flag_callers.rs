//! `swift-flag-parameter-only-selects-branch` over the whole project. A call in another file than
//! the function counts only when what it calls is known:
//! - a global function declared once: a call by its bare name;
//! - a method declared once in a type of the project: a bare or `self` call inside the type or an
//!   extension of it, `T.m(..)` for a type method, `T(..).m(..)`, and `x.m(..)` or `self.x.m(..)`
//!   where every declaration of `x` in the calling function, else in its type, says `T`.
//!
//! Anything else reports nothing.

use super::flag_parameter::{Flag, arguments_of, declared_name, flags, modifier_words, passes_literal};
use super::trees::{child, children, compact, descendants, token};
use std::collections::{BTreeMap, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const TYPES: [&str; 5] = ["class_declaration", "struct_declaration", "enum_declaration", "actor_declaration", "protocol_declaration"];
const EXTENSION: &str = "extension_declaration";
const SCOPES: [&str; 2] = ["function_declaration", "initializer_declaration"];
/// The nodes between an identifier and the parameter or binding that declares it, at most.
const DECLARATION_DEPTH: usize = 4;

/// The flag parameters of the project: those a call of their own file or of another file flags.
pub struct FlagParameterCheck {
    message: String,
}

impl FlagParameterCheck {
    /// The check; `{value}` of the message is the name of the parameter.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl ProjectCheck for FlagParameterCheck {
    fn project(&self, trees: &BTreeMap<String, SyntaxNode>) -> Vec<ProjectMatch> {
        let index = Index::of(trees);
        let mut found = Vec::new();
        for (path, root) in trees {
            for flag in flags(root) {
                if flag.called_here || index.called_elsewhere(path, &flag) {
                    let local = flag.parameter().local;
                    let message = self.message.replace("{value}", token(local).unwrap_or_default());
                    found.push(ProjectMatch { path: path.clone(), span: Some(local.span), message });
                }
            }
        }
        found
    }
}

/// A function declaration: the type that holds it (none for a global one) and whether it is a type method.
struct Declared<'a> {
    owner: Option<String>,
    is_static: bool,
    body: Option<&'a SyntaxNode>,
}

/// A call: the file it is in and the nodes from the root to it, the call last.
struct Call<'a> {
    path: &'a str,
    nodes: Vec<&'a SyntaxNode>,
}

/// The types, functions and calls of the project.
#[derive(Default)]
struct Index<'a> {
    types: HashMap<String, usize>,
    functions: HashMap<&'a str, Vec<Declared<'a>>>,
    calls: HashMap<&'a str, Vec<Call<'a>>>,
}

impl<'a> Index<'a> {
    fn of(trees: &'a BTreeMap<String, SyntaxNode>) -> Self {
        let mut index = Self::default();
        for (path, root) in trees {
            index.visit(path, root, &mut Vec::new());
        }
        index
    }

    fn visit(&mut self, path: &'a str, node: &'a SyntaxNode, above: &mut Vec<&'a SyntaxNode>) {
        above.push(node);
        match node.kind.as_str() {
            kind if TYPES.contains(&kind) => {
                *self.types.entry(type_name(node).unwrap_or_default()).or_default() += 1;
            }
            "function_declaration" => self.function(node, above),
            "postfix_expression" => self.call(path, node, above),
            _ => {}
        }
        node.children.iter().for_each(|part| self.visit(path, part, above));
        above.pop();
    }

    fn function(&mut self, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        let Some(name) = child(node, "function_name").and_then(declared_name) else { return };
        let owner = enclosing_type(above).and_then(type_name);
        let is_static = modifier_words(node).iter().any(|word| matches!(*word, "static" | "class"));
        self.functions.entry(name).or_default().push(Declared { owner, is_static, body: child(node, "function_body") });
    }

    fn call(&mut self, path: &'a str, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        if node.children.get(1).is_some_and(|part| part.kind == "function_call_argument_clause")
            && let Some(name) = called(node).and_then(|(_, name)| name)
        {
            self.calls.entry(name).or_default().push(Call { path, nodes: above.to_vec() });
        }
    }

    fn called_elsewhere(&self, path: &str, flag: &Flag<'_>) -> bool {
        let Some(named) = self.functions.get(flag.function.name) else { return false };
        let Some(own) = named.iter().find(|declared| declared.body.is_some_and(|body| std::ptr::eq(body, flag.function.body))) else { return false };
        let once = named.iter().filter(|other| own.owner.is_none() || other.owner == own.owner).count() == 1;
        let one_type = own.owner.as_ref().is_none_or(|owner| self.types.get(owner) == Some(&1));
        once && one_type
            && self.calls.get(flag.function.name).into_iter().flatten().any(|call| {
                let clause = call.nodes.last().and_then(|node| node.children.get(1));
                call.path != path && clause.is_some_and(|clause| passes_literal(&arguments_of(clause), &flag.function, flag.at)) && receives(call, own)
            })
    }
}

/// The receiver and the name of a call: none as receiver for `name(..)`.
fn called(call: &SyntaxNode) -> Option<(Option<&SyntaxNode>, Option<&str>)> {
    let callee = call.children.first().filter(|node| node.kind == "postfix_expression")?;
    match callee.children.as_slice() {
        [primary] if primary.kind == "primary_expression" => Some((None, declared_name(primary))),
        [receiver, dot, member] if dot.kind == "'.'" => Some((Some(receiver), declared_name(member))),
        _ => None,
    }
}

fn enclosing_type<'a>(above: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    above.iter().rev().find(|node| node.kind == EXTENSION || TYPES.contains(&node.kind.as_str())).copied()
}

/// The name of a type declaration or of the type an extension extends.
fn type_name(node: &SyntaxNode) -> Option<String> {
    node.children.iter().find(|part| part.kind.ends_with("_name") || part.kind == "type_identifier").map(compact)
}

fn receives(call: &Call<'_>, own: &Declared<'_>) -> bool {
    let Some((node, above)) = call.nodes.split_last() else { return false };
    let Some((receiver, _)) = called(node) else { return false };
    let inside = enclosing_type(above).and_then(type_name);
    let Some(owner) = own.owner.as_deref() else {
        return receiver.is_none();
    };
    let Some(receiver) = receiver.map(unwrapped) else {
        return inside.as_deref() == Some(owner);
    };
    match receiver.children.as_slice() {
        [primary] if compact(primary) == "self" => inside.as_deref() == Some(owner),
        [primary] if own.is_static => declared_name(primary) == Some(owner),
        [primary] => declared_name(primary).is_some_and(|name| declared_as(above, name, owner, true)),
        [_, clause] if clause.kind == "function_call_argument_clause" => !own.is_static && creates(receiver, owner),
        [this, dot, member] if dot.kind == "'.'" && compact(this) == "self" => !own.is_static && declared_name(member).is_some_and(|name| declared_as(above, name, owner, false)),
        _ => false,
    }
}

/// The expression under an optional chain: `x` of `x?` and `x!`.
fn unwrapped(receiver: &SyntaxNode) -> &SyntaxNode {
    match receiver.children.as_slice() {
        [inner, mark] if mark.kind != "function_call_argument_clause" && matches!(compact(mark).as_str(), "?" | "!") => inner,
        _ => receiver,
    }
}

/// Whether `expression` is `owner(..)`.
fn creates(expression: &SyntaxNode, owner: &str) -> bool {
    match expression.children.as_slice() {
        [callee, clause] if clause.kind == "function_call_argument_clause" => callee.children.len() == 1 && declared_name(callee) == Some(owner),
        [only] => creates(only, owner),
        _ => false,
    }
}

/// Whether every declaration of `name` that the call can see says `owner`: those of the calling
/// function when `locals` and it has some, else the properties of its type.
fn declared_as(above: &[&SyntaxNode], name: &str, owner: &str, locals: bool) -> bool {
    let mut found = Vec::new();
    let scope = above.iter().rev().find(|node| SCOPES.contains(&node.kind.as_str()));
    if let Some(scope) = scope.filter(|_| locals) {
        bindings(scope, name, owner, &mut Vec::new(), &mut found);
    }
    if found.is_empty() {
        let body = enclosing_type(above).and_then(|own| own.children.iter().find(|part| part.kind.ends_with("_body")));
        for member in body.into_iter().flat_map(|body| body.children.iter()) {
            for data in ["variable_declaration", "constant_declaration"].into_iter().flat_map(|kind| descendants_of_member(member, kind)) {
                bindings(data, name, owner, &mut vec![data], &mut found);
            }
        }
    }
    !found.is_empty() && found.iter().all(|is_owner| *is_owner)
}

/// The declarations of kind `kind` that a type member is, not those inside its functions.
fn descendants_of_member<'a>(member: &'a SyntaxNode, kind: &'a str) -> impl Iterator<Item = &'a SyntaxNode> {
    children(member, "declaration").flat_map(move |declaration| children(declaration, kind))
}

/// Whether each place below `node` that gives `name` a meaning says it is an `owner`: every
/// identifier that is not a plain use, a member name, a type or an argument label.
fn bindings<'a>(node: &'a SyntaxNode, name: &str, owner: &str, path: &mut Vec<&'a SyntaxNode>, found: &mut Vec<bool>) {
    if node.kind == "Identifier" {
        if token(node) == Some(name) && is_binder(path) {
            found.push(says(path, owner));
        }
        return;
    }
    path.push(node);
    node.children.iter().for_each(|part| bindings(part, name, owner, path, found));
    path.pop();
}

fn is_binder(path: &[&SyntaxNode]) -> bool {
    let [.., grand, parent] = path else { return false };
    let uses = ["primary_expression", "postfix_expression", "type_name", "function_name", "function_call_argument", "external_parameter_name"];
    matches!(parent.kind.as_str(), "declaration_identifier" | "label_identifier") && !uses.contains(&grand.kind.as_str())
}

/// Whether the declaration above an identifier writes the type `owner` or creates one.
fn says(path: &[&SyntaxNode], owner: &str) -> bool {
    let annotated = |node: &SyntaxNode| child(node, "type_annotation").map(|a| compact(a).trim_start_matches(':').trim_end_matches(['?', '!']) == owner);
    let holder = |kind: &str| path.iter().rev().take(DECLARATION_DEPTH).find(|node| node.kind == kind).copied();
    if let Some(parameter) = holder("parameter") {
        return annotated(parameter) == Some(true);
    }
    let Some(initializer) = holder("pattern_initializer") else { return false };
    let written = child(initializer, "pattern").and_then(annotated);
    written.unwrap_or_else(|| child(initializer, "initializer").and_then(|value| descendants(value, "expression").into_iter().next()).is_some_and(|value| creates(value, owner)))
}
