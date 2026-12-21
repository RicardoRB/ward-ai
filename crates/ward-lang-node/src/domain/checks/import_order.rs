//! The checks of the order of the import statements of a file.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaf_text, visits};

/// The rank of the imports of a package, of a parent folder and of a sibling file.
const PACKAGE_RANK: u8 = 1;
const PARENT_RANK: u8 = 2;
const SIBLING_RANK: u8 = 3;

/// An import statement with the module it names.
struct Import<'t> {
    statement: &'t SyntaxNode,
    specifier: &'t SyntaxNode,
    module: String,
}

/// The top-level import statements of the file that name a module, in source order.
fn imports(root: &SyntaxNode) -> Vec<Import<'_>> {
    visits(root, &|kind| kind == "importStatement")
        .into_iter()
        .filter_map(|visit| {
            let literal = visits(visit.node, &|kind| kind == "StringLiteral").into_iter().last()?.node;
            let written = leaf_text(literal);
            let module = written.get(1..written.len().checked_sub(1)?)?.to_owned();
            Some(Import { statement: visit.node, specifier: literal, module })
        })
        .collect()
}

/// Each import that sorts before the one above it, when no blank line separates the two. A blank
/// line starts a group that is sorted on its own.
#[must_use]
pub fn import_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    imports(root)
        .windows(2)
        .filter(|pair| pair[1].statement.span.start_line() <= pair[0].statement.span.end_line() + 1)
        .filter(|pair| pair[1].module < pair[0].module)
        .map(|pair| pair[1].specifier.span)
        .collect()
}

/// The group of a module: packages first, then the parent folders, then the siblings.
fn rank(module: &str) -> u8 {
    if module.starts_with("../") || module == ".." {
        PARENT_RANK
    } else if module.starts_with("./") || module == "." {
        SIBLING_RANK
    } else {
        PACKAGE_RANK
    }
}

/// Each import whose group comes before the group of an import above it, anywhere in the file.
#[must_use]
pub fn custom_import_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let mut highest = 0;
    let mut found = Vec::new();
    for import in imports(root) {
        let group = rank(&import.module);
        if group < highest {
            found.push(import.specifier.span);
        }
        highest = highest.max(group);
    }
    found
}
