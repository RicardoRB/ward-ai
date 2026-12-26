//! `swift-flag-parameter-only-selects-branch` over the whole project. A call in another file than
//! the function counts only when what it calls is known:
//! - a global function declared once: a call by its bare name;
//! - a method declared once in its type: a bare, `self` or `super` call in the type, an extension
//!   or a type that inherits it, `T.m(..)` for a type method, and `x.m(..)` where the project says
//!   the type of `x` (see `flag_types`): a declared, created or returned value, a singleton, a
//!   closure or the element of an array. A local `let f = x.m` called with a literal counts too.
//!
//! Anything else reports nothing.

use super::flag_parameter::{Flag, arguments_of, declared_name, flags, modifier_words, passes_literal};
use super::flag_types::{DEPTH, result_of};
use super::trees::{child, compact, descendants, token};
use std::collections::{BTreeMap, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::ProjectCheck;
use ward_analysis_engine::domain::rule::ProjectMatch;

const TYPES: [&str; 5] = ["class_declaration", "struct_declaration", "enum_declaration", "actor_declaration", "protocol_declaration"];
const EXTENSION: &str = "extension_declaration";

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

/// A function declaration: the type that holds it (none for a global one), whether it is a type
/// method and the type it returns.
pub(super) struct Declared<'a> {
    pub(super) owner: Option<String>,
    is_static: bool,
    body: Option<&'a SyntaxNode>,
    pub(super) result: Option<String>,
}

/// A call: the file it is in, the nodes from the root to it, the call last, and what it calls.
struct Call<'a> {
    path: &'a str,
    nodes: Vec<&'a SyntaxNode>,
    receiver: Option<&'a SyntaxNode>,
    /// A call of a local that holds the method, which takes no labels.
    through_value: bool,
}

/// The types, functions, global values and calls of the project.
#[derive(Default)]
pub(super) struct Index<'a> {
    /// The declarations and extensions of each type name.
    pub(super) types: HashMap<String, Vec<&'a SyntaxNode>>,
    /// How often each type name is declared, extensions left out.
    pub(super) declarations: HashMap<String, usize>,
    functions: HashMap<&'a str, Vec<Declared<'a>>>,
    pub(super) globals: Vec<&'a SyntaxNode>,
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

    pub(super) fn named_functions(&self, name: &str) -> impl Iterator<Item = &Declared<'a>> {
        self.functions.get(name).into_iter().flatten()
    }

    fn visit(&mut self, path: &'a str, node: &'a SyntaxNode, above: &mut Vec<&'a SyntaxNode>) {
        above.push(node);
        match node.kind.as_str() {
            kind if TYPES.contains(&kind) => self.declare_type(node, true),
            EXTENSION => self.declare_type(node, false),
            "function_declaration" => self.function(node, above),
            "postfix_expression" => self.call(path, node, above),
            "constant_declaration" | "variable_declaration" if is_global(above) => self.globals.push(node),
            _ => {}
        }
        node.children.iter().for_each(|part| self.visit(path, part, above));
        above.pop();
    }

    fn declare_type(&mut self, node: &'a SyntaxNode, declares: bool) {
        let name = type_name(node).unwrap_or_default();
        if declares {
            *self.declarations.entry(name.clone()).or_default() += 1;
        }
        self.types.entry(name).or_default().push(node);
    }

    fn function(&mut self, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        let Some(name) = child(node, "function_name").and_then(declared_name) else { return };
        let owner = enclosing_type(above).and_then(type_name);
        let is_static = modifier_words(node).iter().any(|word| matches!(*word, "static" | "class"));
        let result = result_of(node, owner.as_deref());
        self.functions.entry(name).or_default().push(Declared { owner, is_static, body: child(node, "function_body"), result });
    }

    fn call(&mut self, path: &'a str, node: &'a SyntaxNode, above: &[&'a SyntaxNode]) {
        if node.children.get(1).is_none_or(|part| part.kind != "function_call_argument_clause") {
            return;
        }
        let Some((receiver, Some(name))) = called(node) else { return };
        let held = receiver.is_none().then(|| held_method(above, name)).flatten();
        let (receiver, name, through_value) = held.map_or((receiver, name, false), |(receiver, method)| (Some(receiver), method, true));
        self.calls.entry(name).or_default().push(Call { path, nodes: above.to_vec(), receiver, through_value });
    }

    fn called_elsewhere(&self, path: &str, flag: &Flag<'_>) -> bool {
        let Some(own) = self.named_functions(flag.function.name).find(|declared| declared.body.is_some_and(|body| std::ptr::eq(body, flag.function.body))) else { return false };
        let once = self.named_functions(flag.function.name).filter(|other| own.owner.is_none() || other.owner == own.owner).count() == 1;
        let one_type = own.owner.as_ref().is_none_or(|owner| self.declarations.get(owner) == Some(&1));
        once && one_type
            && self.calls.get(flag.function.name).into_iter().flatten().any(|call| {
                let clause = call.nodes.last().and_then(|node| node.children.get(1));
                call.path != path && clause.is_some_and(|clause| passes(&arguments_of(clause), flag, call.through_value)) && self.receives(call, flag.function.name, own)
            })
    }

    /// Whether a value of type `owner` runs `own` when it is sent its name.
    fn runs(&self, owner: &str, name: &str, own: &Declared<'a>) -> bool {
        matches!(self.methods(owner, name, DEPTH).as_slice(), [only] if std::ptr::eq(*only, own))
    }

    fn receives(&self, call: &Call<'a>, name: &str, own: &Declared<'a>) -> bool {
        let Some((_, above)) = call.nodes.split_last() else { return false };
        let inside = enclosing_type(above).and_then(type_name);
        let inside_runs = || inside.as_deref().is_some_and(|inside| self.runs(inside, name, own));
        if own.owner.is_none() {
            return call.receiver.is_none() && !super_call(call) && inside.as_deref().is_none_or(|inside| self.methods(inside, name, DEPTH).is_empty());
        }
        let Some(receiver) = call.receiver.map(unwrapped) else {
            if super_call(call) {
                return inside.as_deref().is_some_and(|inside| self.supertypes(inside).any(|parent| self.runs(&parent, name, own)));
            }
            return inside_runs();
        };
        if compact(receiver) == "self" {
            return inside_runs();
        }
        match self.type_name_of(receiver) {
            Some(named) => own.is_static && self.runs(&named, name, own),
            None => !own.is_static && self.type_of(receiver, above, DEPTH).is_some_and(|value| self.runs(&value, name, own)),
        }
    }
}

fn passes(arguments: &[(Option<&str>, &SyntaxNode)], flag: &Flag<'_>, through_value: bool) -> bool {
    if through_value {
        return arguments.get(flag.at).is_some_and(|(label, value)| label.is_none() && matches!(compact(value).as_str(), "true" | "false"));
    }
    passes_literal(arguments, &flag.function, flag.at)
}

/// Whether the call is `super.name(..)`.
fn super_call(call: &Call<'_>) -> bool {
    let callee = call.nodes.last().and_then(|node| node.children.first());
    callee.is_some_and(|callee| !descendants(callee, "superclass_expression").is_empty())
}

fn is_global(above: &[&SyntaxNode]) -> bool {
    !above.iter().any(|node| node.kind.ends_with("_body") || node.kind == "code_block" || node.kind == "closure_expression")
}

/// The receiver and method that the local `name` holds: `let name = receiver.method` in the
/// function around the call.
fn held_method<'a>(above: &[&'a SyntaxNode], name: &str) -> Option<(&'a SyntaxNode, &'a str)> {
    let scope = above.iter().rev().find(|node| node.kind == "function_declaration")?;
    descendants(scope, "pattern_initializer").into_iter().find_map(|initializer| {
        child(initializer, "pattern").and_then(declared_name).filter(|bound| *bound == name)?;
        let value = descendants(child(initializer, "initializer")?, "postfix_expression").into_iter().next()?;
        match value.children.as_slice() {
            [receiver, dot, member] if dot.kind == "'.'" => Some((receiver, declared_name(member)?)),
            _ => None,
        }
    })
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

pub(super) fn enclosing_type<'a>(above: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    above.iter().rev().find(|node| node.kind == EXTENSION || TYPES.contains(&node.kind.as_str())).copied()
}

/// The name of a type declaration or of the type an extension extends.
pub(super) fn type_name(node: &SyntaxNode) -> Option<String> {
    node.children.iter().find(|part| part.kind.ends_with("_name") || part.kind == "type_identifier").map(compact)
}

/// The expression under an optional chain: `x` of `x?` and `x!`.
fn unwrapped(receiver: &SyntaxNode) -> &SyntaxNode {
    match receiver.children.as_slice() {
        [inner, mark] if mark.kind != "function_call_argument_clause" && matches!(compact(mark).as_str(), "?" | "!") => inner,
        _ => receiver,
    }
}
