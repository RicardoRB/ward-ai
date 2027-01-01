//! The callee of the lambda `redundant-lambda` looks at: whether a method group or a delegate value
//! of that name can stand for the lambda.

use super::library::core;
use super::redundant_lambda::{Output, Signature};
use super::redundant_lambda_constructor::tokens;
use super::tree::TypeDecl;
use crate::domain::syntax::{child, children, has_token, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use ward_analysis_api::domain::types::{CallTarget, TypeMembers, UnitTypeFacts};

/// The name the lambda calls, where the lambda is, and the types of its file.
pub(super) struct Callee<'c, 'a> {
    pub name: &'c str,
    pub lambda: Span,
    pub declared: &'c [TypeDecl<'a>],
    pub written: &'c Written,
    pub known: &'c Known<'a>,
}

/// What the declarations of each type of the file write, read once for a type however many lambdas
/// it holds.
#[derive(Default)]
pub(super) struct Written(RefCell<HashMap<*const SyntaxNode, Rc<Names>>>);

#[derive(Default)]
struct Names {
    /// How many methods of each name the declaration writes.
    methods: HashMap<String, usize>,
    readonly_fields: HashSet<String>,
}

impl Written {
    fn of(&self, owner: &TypeDecl<'_>) -> Rc<Names> {
        Rc::clone(self.0.borrow_mut().entry(std::ptr::from_ref(owner.node)).or_insert_with(|| Rc::new(names(owner))))
    }
}

fn names(owner: &TypeDecl<'_>) -> Names {
    let mut found = Names::default();
    for member in &owner.members {
        if member.body.kind == "method_declaration" {
            if let Some(name) = child(member.body, "member_name") {
                *found.methods.entry(name_text(name)).or_default() += 1;
            }
        } else if member.body.kind == "field_declaration" && member.mods.contains("readonly") {
            let declarators = child(member.body, "variable_declarators");
            found.readonly_fields.extend(declarators.into_iter().flat_map(|list| children(list, "variable_declarator")).map(name_text));
        }
    }
    found
}

/// The methods each type has by name, an override and what it overrides counted once.
#[derive(Default)]
pub(super) struct Known<'m>(RefCell<HashMap<*const TypeMembers, Rc<ByName<'m>>>>);

type ByName<'m> = HashMap<&'m str, Vec<&'m CallTarget>>;

impl<'m> Known<'m> {
    fn of(&self, members: &'m TypeMembers) -> Rc<ByName<'m>> {
        Rc::clone(self.0.borrow_mut().entry(std::ptr::from_ref(members)).or_insert_with(|| Rc::new(by_name(members))))
    }
}

fn contains(outer: Span, inner: Span) -> bool {
    outer.start_offset() <= inner.start_offset() && inner.end_offset() <= outer.end_offset()
}

impl<'c, 'a> Callee<'c, 'a> {
    /// The types around the lambda, innermost first.
    fn enclosing(&self) -> impl Iterator<Item = &'c TypeDecl<'a>> {
        let lambda = self.lambda;
        self.declared.iter().rev().filter(move |d| contains(d.node.span, lambda))
    }

    fn member(&self) -> Option<&SyntaxNode> {
        // the members are in the order of the source and do not overlap
        let members = &self.enclosing().next()?.members;
        let at = members.partition_point(|m| m.declaration.span.end_offset() < self.lambda.end_offset());
        members.get(at).map(|m| m.declaration).filter(|declaration| contains(declaration.span, self.lambda))
    }
}

/// Whether the delegate of that name always holds what it holds when the lambda is made: a local or
/// parameter of the member that is never assigned again, or a `readonly` field.
pub(super) fn stable_delegate(callee: &Callee<'_, '_>) -> bool {
    let Some(member) = callee.member() else { return false };
    if declares_local(member, callee.name) {
        return !assigned(member, callee.name);
    }
    callee.enclosing().any(|owner| callee.written.of(owner).readonly_fields.contains(callee.name))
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
pub(super) fn method_fits<'a>(callee: &Callee<'_, 'a>, signature: &Signature, types: &'a UnitTypeFacts) -> bool {
    let local = callee.member().is_some_and(|member| declares_local(member, callee.name));
    !local && only_method(callee, types).is_some_and(|method| fits(method, signature))
}

/// The one method the name means: the nearest enclosing type that has it decides, and no other
/// overload of it can exist.
fn only_method<'a>(callee: &Callee<'_, 'a>, types: &'a UnitTypeFacts) -> Option<&'a CallTarget> {
    for owner in callee.enclosing() {
        let members = types.members_of(&owner.node.span)?;
        let written = callee.written.of(owner).methods.get(callee.name).copied().unwrap_or_default();
        let known = callee.known.of(members);
        let found = known.get(callee.name).map_or(&[][..], Vec::as_slice);
        if written == 0 && found.is_empty() {
            if members.unresolved_methods > 0 {
                return None;
            }
            continue;
        }
        let complete = members.unresolved_methods == 0 || (written == 1 && sees_every_overload(owner, members));
        return match found {
            [only] if written <= 1 && complete => Some(only),
            _ => None,
        };
    }
    None
}

fn by_name(members: &TypeMembers) -> ByName<'_> {
    let mut found = ByName::new();
    for method in members.methods.iter().chain(members.inherited_methods.iter()) {
        let named = found.entry(method.name.as_str()).or_default();
        if !named.iter().any(|other| other.parameters == method.parameters) {
            named.push(method);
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

#[cfg(test)]
mod tests {
    use super::{Known, Written};
    use crate::domain::typed::tree::TypeDecl;
    use std::collections::BTreeSet;
    use std::rc::Rc;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};
    use ward_analysis_api::domain::types::TypeMembers;

    #[test]
    fn a_type_is_read_once_however_many_lambdas_it_holds() {
        let node = SyntaxNode::leaf("class_declaration".to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        let owner = TypeDecl { node: &node, name: "C".to_owned(), mods: BTreeSet::new(), externally_visible: false, members: Vec::new(), attributes: Vec::new() };
        let members = TypeMembers::default();
        let (written, known) = (Written::default(), Known::default());
        assert!(Rc::ptr_eq(&written.of(&owner), &written.of(&owner)));
        assert!(Rc::ptr_eq(&known.of(&members), &known.of(&members)));
    }
}
