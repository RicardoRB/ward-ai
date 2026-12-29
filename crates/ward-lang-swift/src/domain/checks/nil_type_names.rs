//! Collects the type names of a file for `swift-redundant-nil-coalescing`: those it declares, and
//! those whose type may be an optional.
use super::nil_types::TypeNames;
use super::trees::{child, compact, descendants, leaves, token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names the usual generic types give their parameters, which an extension or a protocol reads
/// without declaring them.
const PLACEHOLDERS: [&str; 5] = ["Element", "Value", "Wrapped", "Output", "Success"];

/// The type names of the file that `root` is.
pub(super) fn collect(root: &SyntaxNode) -> TypeNames {
    let declared = declared_types(root);
    let optional = generic_names(root, &declared);
    let mut names = TypeNames { optional, declared };
    follow_aliases(&mut names, root);
    names
}

/// Every type and alias the file declares.
fn declared_types(root: &SyntaxNode) -> BTreeSet<String> {
    let mut declared = BTreeSet::new();
    for kind in ["class_name", "struct_name", "enum_name", "protocol_name", "actor_name", "typealias_name"] {
        declared.extend(descendants(root, kind).into_iter().map(compact));
    }
    declared
}

/// The names that may stand for an optional before any alias is followed: `Optional`, generic
/// parameters, associated types and the placeholders an extension or a protocol borrows.
fn generic_names(root: &SyntaxNode, declared: &BTreeSet<String>) -> BTreeSet<String> {
    let mut optional = BTreeSet::from(["Optional".to_owned()]);
    for generic in descendants(root, "generic_parameter") {
        optional.extend(leaves(generic).first().and_then(|leaf| token(leaf)).map(str::to_owned));
    }
    for associated in descendants(root, "protocol_associated_type_declaration") {
        optional.extend(child(associated, "typealias_name").map(compact));
    }
    let borrows = ["extension_declaration", "protocol_declaration"].iter().any(|kind| !descendants(root, kind).is_empty());
    if borrows {
        let unnamed = PLACEHOLDERS.iter().filter(|name| !declared.contains(**name));
        optional.extend(unnamed.map(|name| (*name).to_owned()));
    }
    optional
}

/// Adds each alias of an optional, and each alias of such an alias.
fn follow_aliases(names: &mut TypeNames, root: &SyntaxNode) {
    let aliases = descendants(root, "typealias_declaration");
    loop {
        let before = names.optional.len();
        for alias in &aliases {
            let target = child(alias, "typealias_assignment").and_then(|a| child(a, "type_"));
            let may_be = target.is_none_or(|target| {
                let (marks, core) = names.peel(target);
                marks > 0 || names.may_be_optional(core)
            });
            if may_be {
                names.optional.extend(child(alias, "typealias_name").map(compact));
            }
        }
        if names.optional.len() == before {
            return;
        }
    }
}
