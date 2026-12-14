//! `method-should-be-property`: a visible instance method of a visible class or struct named `Get`
//! plus a capitalised word, with no parameters and no type parameters, that returns a value other
//! than an array or a task. An override, an interface implementation and the few `Get` methods
//! the language itself asks for are left out; a type whose bases are not all known reports nothing.

use super::tree::type_declarations;
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::UnitTypeFacts;

const LANGUAGE_METHODS: [&str; 6] = ["GetHashCode", "GetEnumerator", "GetAsyncEnumerator", "GetAwaiter", "GetType", "GetObjectData"];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration") && d.externally_visible) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        for member in decl.members.iter().filter(|m| m.body.kind == "method_declaration" && (m.mods.contains("public") || m.mods.contains("protected"))) {
            let Some(name) = child(member.body, "member_name").filter(|n| children(n, "identifier").count() == 1) else { continue };
            let word = name_text(name);
            let skipped = ["static", "override", "async"].iter().any(|m| member.mods.contains(*m));
            if !skipped && is_getter_name(&word) && plain_signature(member.body) && !members.inherited_methods.iter().any(|m| m.name == word) {
                found.push(name.span);
            }
        }
    }
    found
}

fn is_getter_name(name: &str) -> bool {
    !LANGUAGE_METHODS.contains(&name) && name.strip_prefix("Get").and_then(|rest| rest.chars().next()).is_some_and(char::is_uppercase)
}

/// No parameters, no type parameters and a return type that is neither `void`, an array nor a task.
fn plain_signature(method: &SyntaxNode) -> bool {
    let parameters = child(method, "parameter_list").is_some_and(|list| children(list, "parameter").next().is_some());
    if parameters || child(method, "member_name").is_some_and(|n| child(n, "type_argument_list").is_some()) {
        return false;
    }
    let Some(returned) = child(method, "return_type").map(text) else { return false };
    let bare = returned.trim_end_matches('?');
    returned != "void" && !bare.ends_with(']') && !["Task", "ValueTask", "System.Threading.Tasks.Task", "System.Threading.Tasks.ValueTask"].iter().any(|t| bare == *t || bare.starts_with(&format!("{t}<")))
}
