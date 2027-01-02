//! `stream-memory-overload-missing`: `ReadAsync` or `WriteAsync` of a stream called with a
//! `byte[]` buffer, an offset and a count where the `Memory<byte>` overload exists, and a class
//! derived from `Stream` that overrides the array overload of one of them but not the memory one.
//! Both read the project's target framework: the memory overloads are .NET 5 and later.

use super::framework::targets_net;
use super::library::{member_calls, type_of};
use super::tree::{Member, TypeDecl, type_declarations};
use crate::domain::syntax::{child, name_text, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("stream-memory-overload-missing", (KINDS, &[FactKind::Type, FactKind::Members], find)),
];

/// The arguments of a stream call with an array: the array, the offset and the count, and one more.
const MIN_ARRAY_CALL_ARGS: usize = 3;
const MAX_ARRAY_CALL_ARGS: usize = 4;

pub(super) const KINDS: &[&str] = &["primary_expression", "argument_value", "class_declaration"];
const STREAMS: [&str; 3] = ["System.IO.Stream", "System.IO.MemoryStream", "System.IO.FileStream"];
/// The memory overloads exist from this release of .NET on.
const FROM: u32 = 5;
/// The asynchronous method, and the memory type its overload takes.
const PAIRS: [(&str, &str); 2] = [("ReadAsync", "System.Memory"), ("WriteAsync", "System.ReadOnlyMemory")];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    if !targets_net(types, FROM) {
        return Vec::new();
    }
    let mut found = array_calls(root, types);
    found.extend(overrides_without_memory(root, types));
    found
}

fn is_byte_array(ty: &TypeRef) -> bool {
    ty.name == "System.Byte" && ty.array_depth == 1
}

fn array_calls(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    member_calls(root)
        .into_iter()
        .filter(|c| PAIRS.iter().any(|(name, _)| c.name == *name) && (MIN_ARRAY_CALL_ARGS..=MAX_ARRAY_CALL_ARGS).contains(&c.args.len()))
        .filter(|c| type_of(types, c.receiver).is_some_and(|t| t.array_depth == 0 && STREAMS.contains(&t.name.as_str())))
        .filter(|c| type_of(types, c.args[0]).is_some_and(is_byte_array))
        .map(|c| c.node.span)
        .collect()
}

fn overrides_without_memory(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    type_declarations(root)
        .iter()
        .filter(|d| d.node.kind == "class_declaration")
        .filter(|d| types.members_of(&d.node.span).is_some_and(|m| m.ancestors.iter().any(|a| a.name == "System.IO.Stream")))
        .filter(|d| PAIRS.iter().any(|(name, memory)| overrides_array_only(d, name, memory)))
        .map(|d| child(d.node, "identifier").map_or(d.node.span, |n| n.span))
        .collect()
}

/// Whether the class overrides `name` over a byte array and declares no `name` over `memory`.
fn overrides_array_only(decl: &TypeDecl<'_>, name: &str, memory: &str) -> bool {
    let methods = || decl.members.iter().filter(|m| m.body.kind == "method_declaration" && child(m.body, "member_name").map(name_text).as_deref() == Some(name));
    let first_type = |m: &Member<'_>| child(m.body, "parameter_list").and_then(|list| child(list, "parameter")).and_then(|p| child(p, "type_")).map(text).unwrap_or_default();
    let simple = memory.trim_start_matches("System.");
    methods().any(|m| m.mods.contains("override") && first_type(m) == "byte[]") && !methods().any(|m| first_type(m).trim_start_matches("System.").starts_with(&format!("{simple}<")))
}
