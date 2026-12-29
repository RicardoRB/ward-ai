//! The callee of the lambda `redundant-lambda` looks at: whether a method group or a delegate value
//! of that name can stand for the lambda.

use super::library::core;
use super::redundant_lambda::{Output, Signature};
use super::redundant_lambda_constructor::tokens;
use super::tree::TypeDecl;
use crate::domain::syntax::{child, children, has_token, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, TypeMembers, UnitTypeFacts};

/// The name the lambda calls, where the lambda is, and the types of its file.
pub(super) struct Callee<'c, 'a> {
    pub name: &'c str,
    pub lambda: Span,
    pub declared: &'c [TypeDecl<'a>],
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

impl<'a> Callee<'_, 'a> {
    /// The types around the lambda, innermost first.
    fn enclosing(&self) -> impl Iterator<Item = &TypeDecl<'a>> {
        self.declared.iter().rev().filter(|d| contains(d.node.span, self.lambda))
    }

    fn member(&self) -> Option<&SyntaxNode> {
        self.enclosing().next()?.members.iter().find(|m| contains(m.declaration.span, self.lambda)).map(|m| m.declaration)
    }
}

/// Whether the delegate of that name always holds what it holds when the lambda is made: a local or
/// parameter of the member that is never assigned again, or a `readonly` field.
pub(super) fn stable_delegate(callee: &Callee<'_, '_>) -> bool {
    let Some(member) = callee.member() else { return false };
    if declares_local(member, callee.name) {
        return !assigned(member, callee.name);
    }
    callee.enclosing().flat_map(|d| d.members.iter()).any(|m| m.mods.contains("readonly") && m.body.kind == "field_declaration" && declares_field(m.body, callee.name))
}

/// Whether the parameter or local of that name is declared with exactly the type `written`.
pub(super) fn written_as(callee: &Callee<'_, '_>, written: &[String]) -> bool {
    callee.member().and_then(|member| declared_type(member, callee.name)).is_some_and(|found| found == written)
}

/// The tokens of the type the parameter or local `name` under `node` writes.
fn declared_type(node: &SyntaxNode, name: &str) -> Option<Vec<String>> {
    let holds = match node.kind.as_str() {
        "parameter" => name_text(node) == name,
        "local_variable_declaration" => children(node, "local_variable_declarator").any(|d| name_text(d) == name),
        _ => false,
    };
    if holds {
        let written = child(node, "type_").or_else(|| child(child(node, "local_variable_type")?, "type_"))?;
        return Some(tokens(written));
    }
    node.children.iter().find_map(|c| declared_type(c, name))
}

fn declares_field(field: &SyntaxNode, name: &str) -> bool {
    child(field, "variable_declarators").is_some_and(|list| children(list, "variable_declarator").any(|d| name_text(d) == name))
}

fn declares_local(node: &SyntaxNode, name: &str) -> bool {
    let declares = matches!(node.kind.as_str(), "parameter" | "local_variable_declarator" | "local_function_declaration") && name_text(node) == name;
    declares || node.children.iter().any(|c| declares_local(c, name))
}

/// Whether the member assigns the name, or hands it out by `ref` or `out`.
fn assigned(node: &SyntaxNode, name: &str) -> bool {
    let written = match node.children.as_slice() {
        [left, operator, _] if operator.kind == "assignment_operator" => text(core(left)) == name,
        _ => node.kind == "argument" && (has_token(node, "ref") || has_token(node, "out")) && text(node).ends_with(name),
    };
    written || node.children.iter().any(|c| assigned(c, name))
}

/// Whether the method group of that name converts to the delegate with no conversion of a value.
pub(super) fn method_fits(callee: &Callee<'_, '_>, signature: &Signature, types: &UnitTypeFacts) -> bool {
    let local = callee.member().is_some_and(|member| declares_local(member, callee.name));
    !local && only_method(callee, types).is_some_and(|method| fits(&method, signature))
}

/// The one method the name means: the nearest enclosing type that has it decides, and no other
/// overload of it can exist.
fn only_method(callee: &Callee<'_, '_>, types: &UnitTypeFacts) -> Option<CallTarget> {
    for owner in callee.enclosing() {
        let members = types.members_of(&owner.node.span)?;
        let written = owner.members.iter().filter(|m| m.body.kind == "method_declaration" && child(m.body, "member_name").is_some_and(|n| name_text(n) == callee.name)).count();
        let found = named(members, callee.name);
        if written == 0 && found.is_empty() {
            if members.unresolved_methods > 0 {
                return None;
            }
            continue;
        }
        let complete = members.unresolved_methods == 0 || (written == 1 && sees_every_overload(owner, members));
        return match found.as_slice() {
            [only] if written <= 1 && complete => Some((*only).clone()),
            _ => None,
        };
    }
    None
}

/// The methods of that name, an override and what it overrides counted once.
fn named<'m>(members: &'m TypeMembers, name: &str) -> Vec<&'m CallTarget> {
    let mut found: Vec<&CallTarget> = Vec::new();
    for method in members.methods.iter().chain(members.inherited_methods.iter()).filter(|m| m.name == name) {
        if !found.iter().any(|other| other.parameters == method.parameters) {
            found.push(method);
        }
    }
    found
}

/// Whether the declaration in this file is all the type has of its own and inherits only `object`.
fn sees_every_overload(owner: &TypeDecl<'_>, members: &TypeMembers) -> bool {
    !owner.mods.contains("partial") && members.ancestors.iter().all(|a| a.name == "System.Object" || a.name == "System.ValueType")
}

fn fits(method: &CallTarget, signature: &Signature) -> bool {
    let [parameter] = method.parameters.as_slice() else { return false };
    let plain = method.parameter_modifiers.iter().all(Option::is_none) && !method.is_varargs && method.type_parameters.is_empty();
    let conditional = method.annotations.iter().any(|a| a.ends_with("Conditional"));
    let Some(result) = method.return_type.as_ref() else { return false };
    let returns = match &signature.output {
        Output::Void => result.name == "void",
        Output::AnyValue => result.name != "void",
        Output::Exact(expected) => result == expected,
    };
    plain && !conditional && *parameter == signature.input && returns
}
