//! The bindings the imports of a file make: the member of the module each names, the local name,
//! and the module specifier, read from the import statements of the tree.

use super::tokens::{STRING, unquote};
use crate::domain::syntax::{child, leaf_text, leaves};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const DEFAULT: &str = "default";
const STAR: &str = "*";

/// An imported binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedName {
    /// The exported name, `default`, or `*` for a namespace import.
    pub member: String,
    /// The local name the file binds.
    pub local: String,
    /// The module specifier, without quotes.
    pub specifier: String,
    /// Where the imported member is written: the exported name of a named import, the local name
    /// otherwise.
    pub span: Span,
}

/// The bindings `tree` imports, in source order.
#[must_use]
pub fn imported_names(tree: &SyntaxNode) -> Vec<ImportedName> {
    let mut found = Vec::new();
    collect(tree, &mut found);
    found
}

/// The member names `tree` imports: the exported name, `default` for a default import, or `*` for a
/// namespace import.
#[must_use]
pub fn imported_members(tree: &SyntaxNode) -> Vec<String> {
    imported_names(tree)
        .into_iter()
        .map(|name| name.member)
        .collect()
}

fn collect(node: &SyntaxNode, found: &mut Vec<ImportedName>) {
    match node.kind.as_str() {
        "importStatement" => import_statement(node, found),
        "importEqualsDeclaration" => import_equals(node, found),
        _ => node.children.iter().for_each(|c| collect(c, found)),
    }
}

fn push(found: &mut Vec<ImportedName>, member: &str, local: &SyntaxNode, specifier: &str) {
    push_at(found, member, local, specifier, local.span);
}

fn push_at(found: &mut Vec<ImportedName>, member: &str, local: &SyntaxNode, specifier: &str, span: Span) {
    found.push(ImportedName {
        member: member.to_owned(),
        local: leaf_text(local).to_owned(),
        specifier: specifier.to_owned(),
        span,
    });
}

fn import_statement(statement: &SyntaxNode, found: &mut Vec<ImportedName>) {
    let Some(block) = child(statement, "importFromBlock") else {
        return;
    };
    let Some(literal) = module_literal(block) else {
        return;
    };
    let specifier = unquote(leaf_text(literal));
    for part in &block.children {
        match part.kind.as_str() {
            "importDefault" => {
                if let Some(local) = leaves(part).first() {
                    push(found, DEFAULT, local, &specifier);
                }
            }
            "importNamespace" => namespace(part, &specifier, found),
            "importModuleItems" => part
                .children
                .iter()
                .filter(|item| item.kind == "importAliasName")
                .for_each(|item| named(item, &specifier, found)),
            _ => {}
        }
    }
}

/// Reads `import x = require('m')`, the only equals form that binds a module.
fn import_equals(declaration: &SyntaxNode, found: &mut Vec<ImportedName>) {
    let tokens = leaves(declaration);
    if !tokens.iter().any(|leaf| leaf.kind == "'require'") {
        return;
    }
    if let (Some(literal), Some(name)) = (tokens.iter().find(|l| l.kind == STRING), tokens.get(1)) {
        push(found, STAR, name, &unquote(leaf_text(literal)));
    }
}

/// `* as ns` binds the namespace; a bare name is the default export.
fn namespace(part: &SyntaxNode, specifier: &str, found: &mut Vec<ImportedName>) {
    let tokens = leaves(part);
    let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
        return;
    };
    if leaf_text(first) == STAR {
        push(found, STAR, last, specifier);
    } else {
        push(found, DEFAULT, first, specifier);
    }
}

/// `name`, `name as local`, `type name` or `"string" as local`.
fn named(item: &SyntaxNode, specifier: &str, found: &mut Vec<ImportedName>) {
    let exported = child(item, "moduleExportName")
        .map(leaves)
        .unwrap_or_default();
    let local = child(item, "importedBinding")
        .and_then(|binding| leaves(binding).first().copied())
        .or_else(|| exported.last().copied());
    let (Some(local), Some(member)) = (local, exported.first()) else {
        return;
    };
    let name = if member.kind == STRING {
        unquote(leaf_text(member))
    } else {
        leaf_text(member).to_owned()
    };
    push_at(found, &name, local, specifier, member.span);
}

/// The module string: a direct child of the block, or of its `from` clause.
fn module_literal(block: &SyntaxNode) -> Option<&SyntaxNode> {
    match child(block, "importFrom") {
        Some(from) => leaves(from).into_iter().find(|leaf| leaf.kind == STRING),
        None => block.children.iter().find(|leaf| leaf.kind == STRING),
    }
}
