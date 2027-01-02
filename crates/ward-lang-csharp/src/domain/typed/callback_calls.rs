//! `dangerous-call-in-deserialization-callback`: a method that runs while an object is rebuilt from
//! untrusted data (one marked `[OnDeserializing]` or `[OnDeserialized]`, or the `OnDeserialization`
//! method of a type that implements `IDeserializationCallback`) that writes, copies or deletes a
//! file or loads an assembly. `Dispose` and finalizers are left out: they also run for objects that
//! were never deserialized, and they often delete their own temporary files. The call must resolve
//! to the library method, and a call in a closure is left out.

use super::serialized::has_attribute;
use super::tree::{DEFERRED, TypeDecl, has_ancestor, type_declarations};
use crate::domain::syntax::{child, children, name_text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeMembers, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("dangerous-call-in-deserialization-callback", (KINDS, &[FactKind::Members, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["class_declaration", "struct_declaration", "primary_expression"];

const FILE_WRITES: &[&str] = &["AppendAllLines", "AppendAllText", "AppendText", "Copy", "Delete", "WriteAllBytes", "WriteAllLines", "WriteAllText"];
const ASSEMBLY_LOADS: &[&str] = &["GetLoadedModules", "Load", "LoadFrom", "LoadFile", "LoadModule", "LoadWithPartialName", "ReflectionOnlyLoad", "ReflectionOnlyLoadFrom", "UnsafeLoadFrom"];

/// The declaring type of a dangerous method with the names of its dangerous methods.
const DANGEROUS: [(&str, &[&str]); 5] = [
    ("System.IO.File", FILE_WRITES),
    ("System.IO.Directory", &["Delete"]),
    ("System.IO.FileInfo", &["Delete"]),
    ("System.IO.DirectoryInfo", &["Delete"]),
    ("System.Reflection.Assembly", ASSEMBLY_LOADS),
];

const CALLBACK_INTERFACE: &str = "System.Runtime.Serialization.IDeserializationCallback";

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let mut found = Vec::new();
    for decl in type_declarations(root).iter().filter(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration")) {
        let Some(members) = types.members_of(&decl.node.span) else { continue };
        for method in callbacks(decl, members) {
            dangerous_calls(method, types, &mut found);
        }
    }
    found
}

/// The method declarations of `decl` that run during deserialization.
fn callbacks<'a>(decl: &TypeDecl<'a>, members: &TypeMembers) -> Vec<&'a SyntaxNode> {
    let notified = has_ancestor(members, CALLBACK_INTERFACE);
    decl.members
        .iter()
        .filter(|m| m.body.kind == "method_declaration")
        .filter(|m| {
            let (name, arity) = signature(m.body);
            let marked = members.methods.iter().any(|t| t.name == name && t.parameters.len() == arity && ["OnDeserializing", "OnDeserialized"].iter().any(|a| has_attribute(&t.annotations, a)));
            marked || (notified && arity == 1 && name.rsplit('.').next() == Some("OnDeserialization"))
        })
        .map(|m| m.body)
        .collect()
}

/// The name and the number of parameters of a method declaration.
pub(super) fn signature(method: &SyntaxNode) -> (String, usize) {
    let name = child(method, "member_name").map(name_text).unwrap_or_default();
    (name, child(method, "parameter_list").map_or(0, |l| children(l, "parameter").count()))
}

fn dangerous_calls(node: &SyntaxNode, types: &UnitTypeFacts, found: &mut Vec<Span>) {
    if DEFERRED.contains(&node.kind.as_str()) {
        return;
    }
    if node.kind == "primary_expression" && types.call_target(&node.span).is_some_and(is_dangerous) {
        found.push(node.span);
    }
    node.children.iter().for_each(|c| dangerous_calls(c, types, found));
}

fn is_dangerous(target: &ward_analysis_api::domain::types::CallTarget) -> bool {
    target.declaring_type.as_ref().is_some_and(|t| DANGEROUS.iter().any(|(owner, names)| *owner == t.name && names.contains(&target.name.as_str())))
}
