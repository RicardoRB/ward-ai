//! Types that are written out in full where a `type` alias would name them: each type of a parameter, a return value,
//! a field, a `let` or a constant gets a score from its shape, and a type over the limit is reported.
use super::Found;
use crate::domain::trees::{child, children};
use ward_analysis_api::domain::ir::SyntaxNode;

/// What a trait object and a function pointer add to the score, for each level of nesting.
const TRAIT_OBJECT_WEIGHT: u64 = 20;
const BARE_FUNCTION_WEIGHT: u64 = 50;

/// The score above which a type is too complex to write in place.
const LIMIT: u64 = 250;

/// A type written out in a signature, field or binding that a `type` alias would name.
pub(crate) fn type_complexity(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, false, &mut found);
    found
}

/// Reports the types written in the signature, fields and bindings below `node`. The signatures of the functions of
/// a trait impl are left to the trait.
fn visit(node: &SyntaxNode, in_trait_impl: bool, found: &mut Vec<Found>) {
    let in_trait_impl = in_trait_impl || node.kind == "traitImpl";
    for written in written_types(node, in_trait_impl) {
        if score(written, 1, false) > LIMIT {
            found.push(Found::sure(written.span));
        }
    }
    node.children.iter().filter(|c| !is_type(c)).for_each(|c| visit(c, in_trait_impl, found));
}

fn is_type(node: &SyntaxNode) -> bool {
    node.kind == "type_"
}

/// The types that `node` itself writes: for a function its parameter and return types, for a field, a `let` or a
/// constant its type.
fn written_types(node: &SyntaxNode, in_trait_impl: bool) -> Vec<&SyntaxNode> {
    match node.kind.as_str() {
        "function_" if !in_trait_impl => {
            let params = child(node, "functionParameters").into_iter().flat_map(|p| children(p, "functionParam"));
            let typed = params.filter_map(|p| child(p, "functionParamPattern")).filter_map(|p| child(p, "type_"));
            let returned = child(node, "functionReturnType").and_then(|r| child(r, "type_"));
            typed.chain(returned).collect()
        }
        "structField" | "letStatement" | "constantItem" | "staticItem" => children(node, "type_").collect(),
        _ => Vec::new(),
    }
}

/// The score of the type `node` at nesting depth `nest`; `in_bound` is set where `node` names a trait of a trait
/// object or an `impl` type, whose own path adds nothing.
fn score(node: &SyntaxNode, nest: u64, in_bound: bool) -> u64 {
    let (add, deeper, bound) = match node.kind.as_str() {
        "type_" | "typeNoBounds" | "genericArgs" | "genericArgsTypes" => (0, 0, false),
        "referenceType" | "rawPointerType" | "inferredType" => (1, 0, false),
        "typePath" if in_bound => (0, 0, false),
        "typePath" | "qualifiedPathInType" | "tupleType" | "sliceType" | "arrayType" => (10 * nest, 1, false),
        "bareFunctionType" => bare_function(node, nest),
        "traitObjectTypeOneBound" if child(node, "'dyn'").is_some() => (TRAIT_OBJECT_WEIGHT * nest, 0, true),
        "traitObjectTypeOneBound" => (0, 0, false),
        "traitObjectType" => (TRAIT_OBJECT_WEIGHT * nest, 0, true),
        "implTraitType" | "implTraitTypeOneBound" => (0, 0, true),
        "expression" => return 0,
        _ => (0, 0, in_bound),
    };
    add + node.children.iter().map(|c| score(c, nest + deeper, bound)).sum::<u64>()
}

/// A function pointer costs more than a plain type unless it has another ABI than Rust's.
fn bare_function(node: &SyntaxNode, nest: u64) -> (u64, u64, bool) {
    let foreign = child(node, "functionTypeQualifiers").is_some_and(|q| child(q, "'extern'").is_some());
    if foreign { (0, 0, false) } else { (BARE_FUNCTION_WEIGHT * nest, 1, false) }
}
