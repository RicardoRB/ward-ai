//! The type a written Rust type names, in the file and the generics where it is written. A part the
//! index cannot resolve is the unknown type `_`, and a type that is itself unknown gives none.
use super::index::{Index, Resolved};
use super::std_table::{plain, with};
use crate::domain::trees::{child, children, find, name, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeRef;

/// Where a type is written.
pub(super) struct Scope<'a> {
    pub file: &'a str,
    pub generics: BTreeSet<String>,
    pub self_type: Option<TypeRef>,
}

impl<'a> Scope<'a> {
    pub(super) fn new(file: &'a str, generics: BTreeSet<String>, self_type: Option<TypeRef>) -> Self {
        Self { file, generics, self_type }
    }
}

/// The name of an argument that is not known.
pub(super) const UNKNOWN_ARGUMENT: &str = "_";

/// The type that `node` writes, or none when its head is unknown.
pub(super) fn lower(index: &Index, node: &SyntaxNode, scope: &Scope<'_>) -> Option<TypeRef> {
    match node.kind.as_str() {
        "traitObjectTypeOneBound" if has_dyn(node) => dyn_type(index, node, scope),
        "type_" | "typeNoBounds" | "traitObjectTypeOneBound" | "traitBound" | "parenthesizedType" => only_child(index, node, scope),
        "referenceType" => {
            let inner = lower(index, last_type(node)?, scope)?;
            let mutable = node.children.iter().any(|c| c.kind == "'mut'");
            Some(with(if mutable { "&mut" } else { "&" }, vec![inner]))
        }
        "rawPointerType" => {
            let inner = lower(index, last_type(node)?, scope)?;
            let mutable = node.children.iter().any(|c| c.kind == "'mut'");
            Some(with(if mutable { "*mut" } else { "*const" }, vec![inner]))
        }
        "sliceType" => Some(with("[]", vec![argument(index, child(node, "type_")?, scope)])),
        "arrayType" => {
            let length = child(node, "expression").map(text).filter(|n| n.chars().all(|c| c.is_ascii_digit()));
            let label = length.map_or_else(|| "[;]".to_owned(), |n| format!("[;{n}]"));
            Some(with(&label, vec![argument(index, child(node, "type_")?, scope)]))
        }
        "tupleType" => {
            let parts: Vec<TypeRef> = children(node, "type_").map(|part| argument(index, part, scope)).collect();
            Some(if parts.is_empty() { plain("()") } else { with("(,)", parts) })
        }
        "typePath" => path_type(index, node, scope),
        "traitObjectType" => dyn_type(index, node, scope),
        _ => None,
    }
}

fn only_child(index: &Index, node: &SyntaxNode, scope: &Scope<'_>) -> Option<TypeRef> {
    let inner: Vec<&SyntaxNode> = node.children.iter().filter(|c| !c.children.is_empty()).collect();
    match inner.as_slice() {
        [only] => lower(index, only, scope),
        _ => None,
    }
}

fn last_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().rev().find(|c| matches!(c.kind.as_str(), "typeNoBounds" | "type_"))
}

fn argument(index: &Index, node: &SyntaxNode, scope: &Scope<'_>) -> TypeRef {
    lower(index, node, scope).unwrap_or_else(|| plain(UNKNOWN_ARGUMENT))
}

fn has_dyn(node: &SyntaxNode) -> bool {
    node.children.iter().any(|c| c.kind == "'dyn'")
}

/// `dyn Any` and `dyn Any + Send`: the first bound names the type, the others add no method.
fn dyn_type(index: &Index, node: &SyntaxNode, scope: &Scope<'_>) -> Option<TypeRef> {
    let first = find(node, "typePath")?;
    let named = path_type(index, first, scope)?;
    Some(with(&format!("dyn {}", named.name), Vec::new()))
}

fn path_type(index: &Index, path: &SyntaxNode, scope: &Scope<'_>) -> Option<TypeRef> {
    let segments: Vec<&SyntaxNode> = children(path, "typePathSegment").collect();
    let names: Vec<String> = segments.iter().filter_map(|segment| find(segment, "identifier")).map(name).collect();
    if names.len() != segments.len() || names.is_empty() {
        return None;
    }
    if names.len() == 1 && names[0] == "Self" {
        return scope.self_type.clone();
    }
    if names.len() == 1 && scope.generics.contains(&names[0]) {
        return None;
    }
    let arguments: Vec<TypeRef> = segments.last().and_then(|segment| child(segment, "genericArgs")).map(|args| args_of(index, args, scope)).unwrap_or_default();
    match index.resolve(scope.file, &names) {
        Resolved::Std(short) => Some(with(&short, arguments)),
        Resolved::Item(id) => Some(plain(&index.items[id].key)),
        Resolved::External(path) | Resolved::StdPath(path) => Some(with(&path.join("::"), arguments)),
        Resolved::Unknown => None,
    }
}

fn args_of(index: &Index, args: &SyntaxNode, scope: &Scope<'_>) -> Vec<TypeRef> {
    find(args, "genericArgsTypes").map(|types| children(types, "type_").map(|ty| argument(index, ty, scope)).collect()).unwrap_or_default()
}
