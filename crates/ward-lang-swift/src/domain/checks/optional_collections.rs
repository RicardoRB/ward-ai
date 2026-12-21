//! `swift-discouraged-optional-collection`: an optional array, dictionary or set type.
use super::trees::{child, compact, has_token, token};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const TYPES: [&str; 4] = ["class_declaration", "struct_declaration", "enum_declaration", "extension_declaration"];

/// The optional collection types of the file, a parameter of a method of a type that declares a
/// superclass or conformances left out, and the signature or type of an `override`: a requirement
/// of that supertype fixes the type, so only the base declaration is reported.
#[must_use]
pub fn discouraged_optional_collection(root: &SyntaxNode) -> Vec<Span> {
    let mut found = Vec::new();
    visit(root, false, &mut found);
    found
}

fn visit(node: &SyntaxNode, inherits: bool, found: &mut Vec<Span>) {
    if node.kind == "type_" && optional_collection(node) {
        found.push(node.span);
    }
    let inherits = if TYPES.contains(&node.kind.as_str()) { declares_supertypes(node) } else { inherits };
    let overriding = is_override(node);
    for member in &node.children {
        if inherits && node.kind == "function_signature" && member.kind == "parameter_clause" {
            continue;
        }
        if overriding && FIXED_BY_SUPERCLASS.contains(&member.kind.as_str()) {
            continue;
        }
        visit(member, inherits, found);
    }
}

/// The parts of an `override` declaration whose types the overridden declaration fixes.
const FIXED_BY_SUPERCLASS: [&str; 5] = ["function_signature", "parameter_clause", "function_result", "subscript_result", "type_annotation"];

const DECLARATIONS: [&str; 4] = ["function_declaration", "variable_declaration", "initializer_declaration", "subscript_declaration"];

/// Whether `node` is a method, initializer, property or subscript with the `override` modifier.
fn is_override(node: &SyntaxNode) -> bool {
    DECLARATIONS.contains(&node.kind.as_str())
        && node.children.iter().chain(node.children.iter().flat_map(|head| head.children.iter())).any(|modifiers| {
            modifiers.kind == "declaration_modifiers" && has_token(modifiers, "override")
        })
}

fn declares_supertypes(declaration: &SyntaxNode) -> bool {
    let clause = |node: &SyntaxNode| child(node, "type_inheritance_clause").is_some();
    clause(declaration) || declaration.children.iter().any(clause)
}

/// `T?` where `T` is `[E]`, `[K: V]`, or `Array`, `Dictionary` or `Set` with type arguments.
fn optional_collection(node: &SyntaxNode) -> bool {
    let [inner, mark] = node.children.as_slice() else {
        return false;
    };
    token(mark) == Some("?") && collection(inner)
}

fn collection(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "type_" => matches!(node.children.as_slice(), [only] if collection(only)),
        "array_type" | "dictionary_type" => true,
        "type_identifier" => {
            child(node, "generic_argument_clause").is_some()
                && child(node, "type_name")
                    .is_some_and(|name| matches!(compact(name).as_str(), "Array" | "Dictionary" | "Set"))
        }
        _ => false,
    }
}
