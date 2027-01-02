//! The rules on disposable types and the fields they own: a class that creates a disposable field
//! but is not disposable itself (`disposable-field-owner-not-disposable`), a disposable class
//! that never mentions such a field when it disposes (`disposable-field-not-disposed`), a
//! disposable type with a raw handle field and no finalizer (`disposable-type-without-finalizer`)
//! and an unsealed class that lists `IDisposable` but lacks the `Dispose(bool)` of the pattern
//! (`dispose-pattern-incomplete`). The ancestors of the class and the type of each field must be
//! known.

use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, children, is_assignment, name_text, sole_descendant, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("disposable-field-owner-not-disposable", (KINDS, &[FactKind::Members, FactKind::Type], owner_not_disposable)),
    ("disposable-field-not-disposed", (KINDS, &[FactKind::Members, FactKind::Type], field_not_disposed)),
    ("disposable-type-without-finalizer", (KINDS, &[FactKind::Members, FactKind::Type], without_finalizer)),
    ("dispose-pattern-incomplete", (&["class_declaration"], &[FactKind::Shape], pattern_incomplete)),
    ("dispose-without-suppress-finalize", (KINDS, &[FactKind::Members, FactKind::Type], without_suppress_finalize)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "type_"];
const DISPOSABLE: [&str; 2] = ["System.IDisposable", "System.IAsyncDisposable"];
const RAW_HANDLES: [&str; 3] = ["System.IntPtr", "System.UIntPtr", "System.Runtime.InteropServices.HandleRef"];
/// A call that a dispose method makes without leaving the method.
const SELF_CALLS: [&str; 2] = ["Dispose", "DisposeAsync"];

fn implements_disposable(members: &TypeMembers) -> bool {
    members.ancestors.iter().any(|a| DISPOSABLE.contains(&a.name.as_str()))
}

/// Whether the type written in `node` is a disposable one other than a task, which owns nothing to dispose.
fn disposable_type(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let named = types.type_of(&node.span).map(|t| t.name.as_str());
    if named.is_some_and(|n| n.starts_with("System.Threading.Tasks.Task")) {
        return false;
    }
    named.is_some_and(|n| DISPOSABLE.contains(&n)) || types.members_of(&node.span).is_some_and(implements_disposable)
}

fn classes<'a>(root: &'a SyntaxNode, types: &'a UnitTypeFacts) -> impl Iterator<Item = (TypeDecl<'a>, &'a TypeMembers)> {
    type_declarations(root)
        .into_iter()
        .filter(|d| d.node.kind == "class_declaration" && !d.mods.contains("static") && !d.mods.contains("partial"))
        .filter_map(|d| types.members_of(&d.node.span).map(|m| (d, m)))
}

/// The instance fields of a disposable type that the class itself creates, by name and the span of the name.
fn owned_fields(decl: &TypeDecl<'_>, types: &UnitTypeFacts) -> Vec<(String, Span)> {
    let mut found = Vec::new();
    let fields = decl.members.iter().filter(|m| m.body.kind == "field_declaration" && !m.mods.contains("static") && !m.mods.contains("const"));
    for field in fields {
        if !child(field.body, "type_").is_some_and(|t| disposable_type(t, types)) {
            continue;
        }
        for declarator in child(field.body, "variable_declarators").into_iter().flat_map(|d| children(d, "variable_declarator")) {
            let Some(id) = child(declarator, "identifier") else { continue };
            let name = text(id);
            if child(declarator, "variable_initializer").is_some_and(creates) || assigned_new(decl.node, &name) {
                found.push((name, id.span));
            }
        }
    }
    found
}

fn creates(node: &SyntaxNode) -> bool {
    sole_descendant(node, "object_creation_expression").is_some()
}

/// Whether `name = new ...` or `this.name = new ...` occurs under `node`.
fn assigned_new(node: &SyntaxNode, name: &str) -> bool {
    if is_assignment(node) {
        let target = text(&node.children[0]);
        if (target == name || target == format!("this.{name}")) && creates(&node.children[2]) {
            return true;
        }
    }
    node.children.iter().any(|c| assigned_new(c, name))
}

pub(super) fn owner_not_disposable(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    classes(root, types).filter(|(d, m)| !implements_disposable(m) && !owned_fields(d, types).is_empty()).map(|(d, _)| d.name_span()).collect()
}

pub(super) fn field_not_disposed(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for (decl, _) in classes(root, types).filter(|(_, m)| implements_disposable(m)) {
        let disposals: Vec<&Member<'_>> = decl.members.iter().filter(|m| m.body.kind == "method_declaration" && SELF_CALLS.contains(&member_name(m).as_str())).collect();
        if disposals.is_empty() || disposals.iter().any(|m| calls_other_method(m.body)) {
            continue;
        }
        found.extend(owned_fields(&decl, types).into_iter().filter(|(name, _)| !disposals.iter().any(|m| mentions(m.body, name))).map(|(_, span)| span));
    }
    found
}

fn member_name(member: &Member<'_>) -> String {
    child(member.body, "member_name").map(name_text).unwrap_or_default()
}

fn mentions(node: &SyntaxNode, name: &str) -> bool {
    (node.kind == "identifier" && text(node) == name) || node.children.iter().any(|c| mentions(c, name))
}

/// Whether the method calls, by a bare name, a method other than the dispose methods: where the
/// fields get disposed is then out of sight.
fn calls_other_method(node: &SyntaxNode) -> bool {
    let bare = node.kind == "primary_expression"
        && matches!(node.children.as_slice(), [callee, open, ..] if text(open) == "(" && matches!(callee.children.as_slice(), [only] if only.kind == "simple_name" && !SELF_CALLS.contains(&name_text(only).as_str())));
    bare || node.children.iter().any(calls_other_method)
}

pub(super) fn without_finalizer(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .into_iter()
        .filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && !d.mods.contains("partial"))
        .filter(|d| types.members_of(&d.node.span).is_some_and(implements_disposable))
        .filter(|d| !d.members.iter().any(|m| m.body.kind == "finalizer_declaration") && holds_raw_handle(d, types))
        .map(|d| d.name_span())
        .collect()
}

fn holds_raw_handle(decl: &TypeDecl<'_>, types: &UnitTypeFacts) -> bool {
    let fields = decl.members.iter().filter(|m| m.body.kind == "field_declaration" && !m.mods.contains("static") && !m.mods.contains("const"));
    fields.filter_map(|f| child(f.body, "type_")).any(|t| raw_handle(t, types))
}

/// A field type that is a raw handle. The library table does not declare `IntPtr` and its kin, so
/// their written names count when the facts resolve the type to nothing else.
fn raw_handle(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    match types.type_of(&node.span) {
        Some(ty) => ty.array_depth == 0 && RAW_HANDLES.contains(&ty.name.as_str()),
        None => RAW_HANDLES.iter().any(|full| text(node) == *full || full.rsplit('.').next().is_some_and(|short| text(node) == short)),
    }
}

pub(super) fn pattern_incomplete(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let lists_disposable = |d: &TypeDecl<'_>| types.shape_of(&d.node.span).is_some_and(|s| s.supertypes.iter().any(|t| t.name == "System.IDisposable"));
    type_declarations(root)
        .into_iter()
        .filter(|d| d.node.kind == "class_declaration" && d.externally_visible && !d.mods.contains("sealed") && !d.mods.contains("static") && !d.mods.contains("partial"))
        .filter(|d| lists_disposable(d) && !has_protected_virtual_dispose(d))
        .map(|d| d.name_span())
        .collect()
}

/// A `Dispose(bool)` that a derived class can override.
fn has_protected_virtual_dispose(decl: &TypeDecl<'_>) -> bool {
    decl.members.iter().filter(|m| m.body.kind == "method_declaration" && member_name(m) == "Dispose" && takes_one_bool(m.body)).any(|m| m.mods.contains("protected") && ["virtual", "override", "abstract"].iter().any(|w| m.mods.contains(*w)))
}

fn takes_one_bool(method: &SyntaxNode) -> bool {
    let Some(list) = child(method, "parameter_list") else { return false };
    matches!(children(list, "parameter").collect::<Vec<_>>().as_slice(), [only] if child(only, "type_").is_some_and(|t| text(t) == "bool"))
}

/// `dispose-without-suppress-finalize`: the public `Dispose()` of a disposable class that can be
/// derived from or has a finalizer, with a body that neither calls `GC.SuppressFinalize` nor hands
/// over to another method of the class by a bare name, nor calls `base`.
pub(super) fn without_suppress_finalize(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for (decl, _) in classes(root, types).filter(|(_, m)| implements_disposable(m)) {
        let has_finalizer = decl.members.iter().any(|m| m.body.kind == "finalizer_declaration");
        if decl.mods.contains("sealed") && !has_finalizer {
            continue;
        }
        let disposals = decl.members.iter().filter(|m| plain_dispose(m)).filter(|m| !suppresses_or_defers(m.body));
        found.extend(disposals.filter_map(|m| child(m.body, "member_name")).map(|name| name.span));
    }
    found
}

/// A public instance `Dispose()` with a body that nothing overrides or hides.
fn plain_dispose(member: &Member<'_>) -> bool {
    let no_parameters = child(member.body, "parameter_list").is_none_or(|l| children(l, "parameter").next().is_none());
    member.body.kind == "method_declaration"
        && member_name(member) == "Dispose"
        && no_parameters
        && member.mods.contains("public")
        && ["override", "abstract", "static", "extern", "new"].iter().all(|m| !member.mods.contains(*m))
        && child(member.body, "method_body").is_some()
}

fn suppresses_or_defers(method: &SyntaxNode) -> bool {
    let body = child(method, "method_body").map(text).unwrap_or_default();
    body.contains("SuppressFinalize") || body.contains("base.") || calls_other_method(method)
}
