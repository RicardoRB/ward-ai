//! `span-instead-of-readonly-span`: a `Span<T>` parameter of a method that never
//! changes what it points to. Every use of the parameter must be a read the rule knows: its
//! length, its `IsEmpty`, `ToArray`, `CopyTo` or `TryCopyTo`, an element read, or a `foreach` over
//! it; handing it to any other call or storing it counts as a possible write. The method must be
//! one whose signature can change without a caller, an override or an implemented interface
//! noticing: not virtual, abstract, an override, an explicit interface implementation, nor a public
//! or protected method of a type with interfaces, and not used by name as a delegate.

use super::body_locals::{Owner, Role, Use, Variable, scopes_of, variables};
use super::tree::{Member, type_declarations};
use crate::domain::syntax::{child, children, contains, name, text};
use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::scope::UnitScopes;
use ward_analysis_api::domain::types::{TypeKind, TypeMembers, TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("span-instead-of-readonly-span", (KINDS, &[FactKind::Type, FactKind::Members], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "class_declaration", "struct_declaration", "record_declaration"];
const SPAN: &str = "System.Span";
const READS: [&str; 5] = ["Length", "IsEmpty", "ToArray", "CopyTo", "TryCopyTo"];
/// What stops a method from changing its parameter types freely.
const FIXED: [&str; 6] = ["virtual", "abstract", "override", "extern", "partial", "new"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    // Filled at the first method that needs it: one walk of the file answers for every method.
    let values = OnceCell::new();
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration" | "record_declaration")) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        for method in decl.members.iter().filter(|m| m.body.kind == "method_declaration" && changeable(m, members) && takes_span(m.body, types)) {
            let spans = parameters(method.body, types, &scopes);
            if !spans.is_empty() && !used_as_value(method, values.get_or_init(|| names_used_as_value(root))) {
                found.extend(spans);
            }
        }
    }
    found
}

/// Whether the signature of the method can change without breaking an interface it implements.
fn changeable(method: &Member<'_>, members: &TypeMembers) -> bool {
    let explicit = child(method.body, "member_name").is_some_and(|n| text(n).contains('.'));
    let kinds_known = members.ancestor_kinds.len() == members.ancestors.len();
    let may_implement = method.mods.contains("public") && (!kinds_known || members.ancestor_kinds.contains(&TypeKind::Interface));
    !explicit && !may_implement && FIXED.iter().all(|m| !method.mods.contains(*m))
}

/// Whether the name of the method appears in the file anywhere but as a call or its declaration.
fn used_as_value(method: &Member<'_>, values: &HashSet<String>) -> bool {
    child(method.body, "member_name").map(text).is_none_or(|name| values.contains(&name))
}

/// Every name that appears in the file anywhere but as a call of that name or its declaration.
fn names_used_as_value(root: &SyntaxNode) -> HashSet<String> {
    let mut names = Names::default();
    names.walk(root);
    names.used
}

/// The names found so far, and how many calls and declarations around the node being walked spell
/// each name: an identifier under one of its own is not a use of it.
#[derive(Default)]
struct Names {
    used: HashSet<String>,
    excluded: HashMap<String, usize>,
}

impl Names {
    fn walk(&mut self, node: &SyntaxNode) {
        match node.children.as_slice() {
            [callee, open, rest @ ..] if node.kind == "primary_expression" && text(open) == "(" => {
                self.walk_excluding(callee_name(callee), std::slice::from_ref(callee));
                self.walk(open);
                rest.iter().for_each(|c| self.walk(c));
            }
            children if node.kind == "member_name" => self.walk_excluding(Some(text(node)), children),
            children => {
                self.record(node);
                children.iter().for_each(|c| self.walk(c));
            }
        }
    }

    fn walk_excluding(&mut self, name: Option<String>, nodes: &[SyntaxNode]) {
        if let Some(name) = &name {
            *self.excluded.entry(name.clone()).or_default() += 1;
        }
        nodes.iter().for_each(|c| self.walk(c));
        if let Some(count) = name.and_then(|name| self.excluded.get_mut(&name)) {
            *count -= 1;
        }
    }

    fn record(&mut self, node: &SyntaxNode) {
        if node.kind == "identifier" {
            let name = text(node);
            if self.excluded.get(&name).is_none_or(|count| *count == 0) {
                self.used.insert(name);
            }
        }
    }
}

/// The last name of a callee: `Name`, `x.Name` or `x.Name<T>`.
fn callee_name(callee: &SyntaxNode) -> Option<String> {
    match callee.children.as_slice() {
        [only] if only.kind == "simple_name" => child(only, "identifier").map(text),
        [_, dot, name, ..] if text(dot) == "." => Some(text(name)),
        _ => None,
    }
}

fn parameters(method: &SyntaxNode, types: &UnitTypeFacts, scopes: &UnitScopes) -> Vec<Span> {
    let targets = write_targets(method);
    let modified: Vec<usize> = child(method, "parameter_list").into_iter().flat_map(|list| children(list, "parameter")).filter(|p| child(p, "parameter_modifier").is_some()).filter_map(|p| name(p)).map(|n| n.span.start_offset()).collect();
    variables(method, scopes)
        .iter()
        .filter(|v| v.owner == Owner::Parameter && !modified.contains(&v.ident.span.start_offset()) && writable_type(v, types) && !v.uses.is_empty() && v.uses.iter().all(|u| reads_only(u, &targets)))
        .filter_map(|v| v.written.map(|w| w.span))
        .collect()
}

/// Whether a parameter of the method is written as a `Span<T>`, asked before its uses are followed.
fn takes_span(method: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    child(method, "parameter_list").into_iter().flat_map(|list| children(list, "parameter")).any(|p| is_span(child(p, "type_"), types))
}

fn writable_type(variable: &Variable<'_>, types: &UnitTypeFacts) -> bool {
    is_span(variable.written, types)
}

fn is_span(written: Option<&SyntaxNode>, types: &UnitTypeFacts) -> bool {
    written.and_then(|w| types.type_of(&w.span)).is_some_and(|t: &TypeRef| t.array_depth == 0 && t.arguments.len() == 1 && t.name == SPAN)
}

fn reads_only(use_: &Use<'_>, targets: &[Span]) -> bool {
    match use_.role {
        Role::Foreach => child(use_.parent, "ref_kind").is_none(),
        Role::Receiver => match use_.member() {
            Some(member) => READS.contains(&member.as_str()),
            None => use_.parent.children.get(1).is_some_and(|open| text(open) == "[") && !targets.iter().any(|t| contains(t, &use_.parent.span)),
        },
        _ => false,
    }
}

/// The expressions of the method that an assignment, an increment, a `ref` or an address changes or hands out.
fn write_targets(method: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    collect_targets(method, &mut found);
    found
}

fn collect_targets(node: &SyntaxNode, found: &mut Vec<Span>) {
    match (node.kind.as_str(), node.children.as_slice()) {
        ("expression", [target, op, _]) if op.kind == "assignment_operator" => found.push(target.span),
        ("primary_expression", [target, op]) if matches!(text(op).as_str(), "++" | "--") => found.push(target.span),
        ("pre_increment_expression" | "pre_decrement_expression", [_, target]) => found.push(target.span),
        ("variable_reference" | "addressof_expression", [.., target]) => found.push(target.span),
        _ => {}
    }
    // What follows a `ref` keyword (`ref` locals, `ref` returns, `ref` arguments) can be written through.
    if let Some(at) = node.children.iter().position(|c| c.kind == "'ref'") {
        found.extend(node.children[at + 1..].iter().map(|c| c.span));
    }
    node.children.iter().for_each(|c| collect_targets(c, found));
}
