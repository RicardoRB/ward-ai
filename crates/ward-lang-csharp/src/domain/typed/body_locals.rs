//! What the rules that follow one value through a method share: the variables of the method (its
//! parameters and locals), each with every use of it and how that use sits in its expression. A use
//! says whether the value is only read as the object of a member access, enumerated by a `foreach`,
//! passed as a plain argument, awaited, assigned, or goes anywhere else; a rule that needs the
//! value not to escape accepts the first few and stays silent on the others. Names are resolved by
//! the scope analysis of the file, so a shadowing name or a field of the same name is not a use.

use super::library::core;
use super::tree::DEFERRED;
use crate::domain::scopes::CSharpScopes;
use crate::domain::syntax::{ASSIGNMENT_PARTS, child, children, contains, has_token, name, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::UnitScopes;

/// The kinds of node that hold the statements of one method.
const METHODS: [&str; 4] = ["method_declaration", "constructor_declaration", "operator_declaration", "accessor_declaration"];
/// The kinds that only wrap the expression they hold when they have one child.
const WRAPPERS: [&str; 8] = ["primary_expression", "expression", "non_assignment_expression", "conditional_expression", "operator_expression", "shift_expression", "range_expression", "unary_expression"];

/// How a use of a variable sits in its expression.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    /// `x.Name`, `x?.Name` or `x[index]`: the value is read, not handed on.
    Receiver,
    /// The collection of a `foreach`.
    Foreach,
    /// A plain by-value argument of a call or a creation.
    Argument,
    /// The operand of `await`.
    Await,
    /// The target of a plain `=`.
    Assign,
    /// A write that is not a plain assignment, a `ref`, `out` or `in` argument, or an address.
    Escape,
    /// Anything else: returned, stored, compared, converted, captured by a nested expression.
    Other,
}

/// One use of a variable.
pub(super) struct Use<'a> {
    pub ident: &'a SyntaxNode,
    /// The outermost node that stands for the value of the name.
    pub top: &'a SyntaxNode,
    pub parent: &'a SyntaxNode,
    /// The parent of `parent`.
    pub grand: Option<&'a SyntaxNode>,
    pub role: Role,
    /// Whether the use is inside a lambda or local function that does not declare the variable.
    pub captured: bool,
}

impl Use<'_> {
    /// The name `Name` of `x.Name` or `x?.Name`, when the use is the object of a member access.
    pub(super) fn member(&self) -> Option<String> {
        match self.parent.children.as_slice() {
            [_, dot, name] if self.role == Role::Receiver && text(dot) == "." && name.kind == "identifier" => Some(text(name)),
            [_, question, dot, name, ..] if self.role == Role::Receiver && text(question) == "?" && text(dot) == "." && name.kind == "identifier" => Some(text(name)),
            _ => None,
        }
    }

    /// The call `x.Name(...)` or `x?.Name(...)`, when the use is the object of a member access that is called.
    pub(super) fn call(&self) -> Option<&SyntaxNode> {
        self.member()?;
        if let [_, _, _, _, access, ..] = self.parent.children.as_slice() {
            return (access.kind == "dependent_access" && access.children.first().is_some_and(|open| text(open) == "(")).then_some(self.parent);
        }
        let grand = self.grand?;
        (grand.kind == "primary_expression" && grand.children.get(1).is_some_and(|open| text(open) == "(") && grand.children[0].span == self.parent.span).then_some(grand)
    }

    /// Whether the use may change the variable.
    pub(super) fn writes(&self) -> bool {
        matches!(self.role, Role::Assign | Role::Escape)
    }
}

/// Where a variable is declared.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Owner {
    Parameter,
    Local,
    /// A local of a `using` declaration or of the resource of a `using` statement.
    Using,
}

/// A parameter or local of a method with all its uses.
pub(super) struct Variable<'a> {
    pub ident: &'a SyntaxNode,
    pub owner: Owner,
    /// The `type_` node that writes the type; none for `var`.
    pub written: Option<&'a SyntaxNode>,
    /// The expression a local starts with.
    pub init: Option<&'a SyntaxNode>,
    pub uses: Vec<Use<'a>>,
}

impl Variable<'_> {
    pub(super) fn writes(&self) -> bool {
        self.uses.iter().any(Use::writes)
    }
}

/// The methods, constructors, operators and accessors of the tree.
pub(super) fn methods(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_methods(root, &mut found);
    found
}

fn collect_methods<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if METHODS.contains(&node.kind.as_str()) {
        found.push(node);
    }
    node.children.iter().for_each(|c| collect_methods(c, found));
}

/// The scope analysis of the file, to compute once for the methods of one tree.
pub(super) fn scopes_of(root: &SyntaxNode) -> UnitScopes {
    CSharpScopes::of(root)
}

/// The block that holds the statements of the method.
pub(super) fn block_of(method: &SyntaxNode) -> Option<&SyntaxNode> {
    let body = child(method, "method_body").or_else(|| child(method, "accessor_body"))?;
    child(body, "block")
}

/// The parameters and locals of `method`, each with its uses.
pub(super) fn variables<'a>(method: &'a SyntaxNode, scopes: &UnitScopes) -> Vec<Variable<'a>> {
    let mut found = Vec::new();
    for parameter in child(method, "parameter_list").into_iter().flat_map(|list| children(list, "parameter")) {
        if let Some(ident) = name(parameter) {
            found.push(Variable { ident, owner: Owner::Parameter, written: child(parameter, "type_"), init: None, uses: Vec::new() });
        }
    }
    declare_locals(method, Owner::Local, &mut found);
    let by_declaration: HashMap<usize, usize> = found.iter().enumerate().map(|(i, v)| (v.ident.span.start_offset(), i)).collect();
    let resolved: HashMap<usize, usize> = scopes
        .references()
        .iter()
        .filter_map(|r| Some((r.span.start_offset(), *by_declaration.get(&r.resolved.as_ref()?.declaration.start_offset())?)))
        .collect();
    let mut stack = Vec::new();
    collect_uses(method, &mut stack, &resolved, &mut found);
    found
}

fn declare_locals<'a>(node: &'a SyntaxNode, owner: Owner, found: &mut Vec<Variable<'a>>) {
    let owner = match node.kind.as_str() {
        "using_declaration" | "resource_acquisition" => Owner::Using,
        _ => owner,
    };
    if matches!(node.kind.as_str(), "local_variable_declaration" | "non_ref_local_variable_declaration") {
        let written = child(node, "local_variable_type").and_then(|t| child(t, "type_"));
        for declarator in children(node, "local_variable_declarator") {
            let Some(ident) = name(declarator) else { continue };
            let init = child(declarator, "local_variable_initializer").and_then(|i| i.children.first()).map(core);
            found.push(Variable { ident, owner, written, init, uses: Vec::new() });
        }
    }
    let inner = if node.kind == "using_statement" { Owner::Local } else { owner };
    node.children.iter().for_each(|c| declare_locals(c, inner, found));
}

fn collect_uses<'a>(node: &'a SyntaxNode, stack: &mut Vec<&'a SyntaxNode>, resolved: &HashMap<usize, usize>, found: &mut [Variable<'a>]) {
    if node.kind == "simple_name"
        && let Some(ident) = name(node)
        && let Some(&index) = resolved.get(&ident.span.start_offset())
    {
        let captured = stack.iter().any(|n| DEFERRED.contains(&n.kind.as_str()) && !contains(&n.span, &found[index].ident.span));
        found[index].uses.push(make_use(ident, node, stack, captured));
    }
    stack.push(node);
    for c in &node.children {
        collect_uses(c, stack, resolved, found);
    }
    stack.pop();
}

fn make_use<'a>(ident: &'a SyntaxNode, simple: &'a SyntaxNode, stack: &[&'a SyntaxNode], captured: bool) -> Use<'a> {
    let mut top = simple;
    let mut depth = stack.len();
    while depth > 0 && stack[depth - 1].children.len() == 1 && WRAPPERS.contains(&stack[depth - 1].kind.as_str()) {
        depth -= 1;
        top = stack[depth];
    }
    let parent = depth.checked_sub(1).map_or(top, |i| stack[i]);
    let grand = depth.checked_sub(2).map(|i| stack[i]);
    Use { ident, top, parent, grand, role: role_of(top, parent), captured }
}

fn role_of(top: &SyntaxNode, parent: &SyntaxNode) -> Role {
    let first = parent.children.first().is_some_and(|f| f.span == top.span);
    match parent.kind.as_str() {
        "primary_expression" if first => match parent.children.get(1).map(text).as_deref() {
            Some("." | "?" | "[") => Role::Receiver,
            Some("++" | "--") => Role::Escape,
            _ => Role::Other,
        },
        "argument_value" if parent.children.len() == 1 => Role::Argument,
        "argument_value" | "variable_reference" | "addressof_expression" | "tuple_element" => Role::Escape,
        "unary_expression" if has_token(parent, "++") || has_token(parent, "--") => Role::Escape,
        "expression" if parent.children.len() == ASSIGNMENT_PARTS && first && parent.children[1].kind == "assignment_operator" => {
            if text(&parent.children[1]) == "=" { Role::Assign } else { Role::Escape }
        }
        "foreach_statement" => Role::Foreach,
        "await_expression" => Role::Await,
        _ => Role::Other,
    }
}
