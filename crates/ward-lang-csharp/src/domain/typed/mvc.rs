//! The rules on the action methods of an MVC controller: `action-missing-antiforgery` and
//! `action-missing-http-verb`. A controller is a class whose ancestors hold the ASP.NET Core or
//! the ASP.NET MVC 5 `Controller`; a class marked `[ApiController]` is left out, because such a
//! controller serves programs that do not send ambient credentials. Attributes are read as
//! written, in or out of their namespace. An action is a public, non-static method that is not an
//! override and not marked `[NonAction]`.

use super::serialized::has_attribute;
use crate::domain::syntax::attribute_names;
use super::tree::{TypeDecl, type_declarations};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("action-missing-antiforgery", (KINDS, &[FactKind::Members], missing_antiforgery)),
    ("action-missing-http-verb", (KINDS, &[FactKind::Members], missing_verb)),
];

pub(super) const KINDS: &[&str] = &["class_declaration"];
const CONTROLLERS: [&str; 2] = ["Microsoft.AspNetCore.Mvc.Controller", "System.Web.Mvc.Controller"];
/// The verbs that carry a change.
const MODIFYING: [&str; 4] = ["HttpPost", "HttpPut", "HttpPatch", "HttpDelete"];
/// The words a method that changes data starts with.
const CHANGING: [&str; 17] = ["Create", "Edit", "Update", "Delete", "Remove", "Save", "Add", "Insert", "Post", "Put", "Patch", "Submit", "Upload", "Transfer", "Change", "Reset", "Cancel"];

/// The controllers of the tree: the class and the attributes it is marked with.
fn controllers<'a>(root: &'a SyntaxNode, types: &UnitTypeFacts) -> Vec<(TypeDecl<'a>, Vec<String>)> {
    type_declarations(root)
        .into_iter()
        .filter(|d| d.node.kind == "class_declaration")
        .filter_map(|d| {
            let members = types.members_of(&d.node.span)?;
            let controller = members.ancestors.iter().any(|a| CONTROLLERS.contains(&a.name.as_str()));
            (controller && !has_attribute(&members.annotations, "ApiController")).then(|| (d, members.annotations.clone()))
        })
        .collect()
}

/// The action methods of the controller, each with its attributes.
fn actions<'a, 'd>(decl: &'d TypeDecl<'a>) -> impl Iterator<Item = (&'a SyntaxNode, Vec<String>)> + 'd {
    decl.members
        .iter()
        .filter(|m| m.body.kind == "method_declaration" && m.mods.contains("public"))
        .filter(|m| !m.mods.contains("static") && !m.mods.contains("override"))
        .map(|m| (m.body, attribute_names(m.declaration)))
        .filter(|(_, attributes)| !has_attribute(attributes, "NonAction"))
}

fn mentions_antiforgery(attributes: &[String]) -> bool {
    attributes.iter().any(|a| a.to_ascii_lowercase().contains("antiforgery"))
}

/// An action marked with a verb that changes data, with no antiforgery attribute on it or its class.
pub(super) fn missing_antiforgery(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    if types.project().is_some_and(|project| project.antiforgery_filter) {
        return found;
    }
    for (decl, _) in controllers(root, types).iter().filter(|(_, class)| !mentions_antiforgery(class)) {
        found.extend(actions(decl).filter(|(_, a)| MODIFYING.iter().any(|v| has_attribute(a, v)) && !mentions_antiforgery(a)).map(|(m, _)| m.span));
    }
    found
}

/// An action that takes input, returns a result, is named like a change, and has no verb attribute, while no other
/// method of the same name has one (a form shown by GET and handled by POST is one action name).
pub(super) fn missing_verb(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for (decl, _) in controllers(root, types) {
        let all: Vec<_> = actions(&decl).collect();
        for (method, attributes) in all.iter().filter(|(m, a)| !has_verb(a) && changes_data(m) && takes_input(m) && returns_result(m)) {
            let name = method_name(method);
            let paired = all.iter().any(|(other, other_attributes)| method_name(other) == name && has_verb(other_attributes));
            if !paired && !attributes.iter().any(|a| a == "Route") {
                found.push(method.span);
            }
        }
    }
    found
}

fn has_verb(attributes: &[String]) -> bool {
    attributes.iter().filter_map(|a| a.rsplit('.').next()).any(|last| last.starts_with("Http") || last == "AcceptVerbs")
}

fn method_name(method: &SyntaxNode) -> String {
    crate::domain::syntax::child(method, "member_name").map(crate::domain::syntax::name_text).unwrap_or_default()
}

fn changes_data(method: &SyntaxNode) -> bool {
    let name = method_name(method);
    CHANGING.iter().any(|word| name.strip_prefix(word).is_some_and(|rest| rest.chars().next().is_none_or(|c| !c.is_ascii_lowercase())))
}

/// Whether the declared return type names a result (`IActionResult`, `Task<ActionResult<T>>`), which a helper that returns data does not.
fn returns_result(method: &SyntaxNode) -> bool {
    method.children.iter().take_while(|c| c.kind != "member_name").any(|c| crate::domain::syntax::text(c).contains("Result"))
}

fn takes_input(method: &SyntaxNode) -> bool {
    crate::domain::syntax::child(method, "parameter_list").is_some_and(|list| crate::domain::syntax::children(list, "parameter").next().is_some())
}
