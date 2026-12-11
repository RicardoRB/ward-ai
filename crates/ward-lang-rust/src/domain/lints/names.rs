//! Names that a file declares or imports and then never spells again. The scan reads names, not resolution, so a
//! name that another file uses, or a trait imported only for its methods, looks unused: a dead item and an import named with a capital are low, an unused function or module import is sure.
use super::Found;
use crate::domain::trees::{child, children, count_tokens, leaf, name, text};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const IDENTIFIER: &str = "NON_KEYWORD_IDENTIFIER";
/// Declarations that rustc reports as dead when nothing uses them.
const DECLARATIONS: [&str; 7] = [
    "function_", "constantItem", "staticItem", "structStruct", "tupleStruct", "enumeration", "typeAlias",
];
/// Attributes that leave an item as private and unused as it is.
const HARMLESS: [&str; 7] = ["derive", "allow", "inline", "must_use", "repr", "deprecated", "doc"];
/// Traits that a file imports for the methods they add, so their name is never spelled again.
const TRAITS_FOR_METHODS: [&str; 28] = [
    "Read", "Write", "BufRead", "Seek", "FromStr", "Hash", "Hasher", "Borrow", "BorrowMut", "Deref", "DerefMut",
    "FromIterator", "TryInto", "TryFrom", "Future", "IsTerminal", "BuildHasher", "AsFd", "AsRawFd", "FromRawFd",
    "IntoRawFd", "AsRawHandle", "FromRawHandle", "IntoRawHandle", "AsRawSocket", "FromRawSocket", "IntoRawSocket",
    "Any",
];

/// Traits that a file imports and then reaches only through their method names, with the methods they add.
const TRAIT_METHODS: [(&str, &[&str]); 2] =
    [("Context", &["context", "with_context"]), ("WrapErr", &["wrap_err", "wrap_err_with"])];

pub(super) fn dead_code(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    if !declares_files(root) {
        visit_items(root, root, &mut found);
    }
    found
}

/// Whether the file declares a module that lives in another file, which may use the private items of this one.
fn declares_files(node: &SyntaxNode) -> bool {
    let outside = node.kind == "module" && !node.children.iter().any(|c| c.kind == "'{'");
    outside || node.children.iter().any(declares_files)
}

fn visit_items(root: &SyntaxNode, node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "item" {
        if tests_only(node) {
            return;
        }
        found.extend(unused_declaration(root, node));
    }
    node.children.iter().for_each(|c| visit_items(root, c, found));
}

fn tests_only(item: &SyntaxNode) -> bool {
    children(item, "outerAttribute").any(|a| text(a).starts_with("#[cfg(test"))
}

fn unused_declaration(root: &SyntaxNode, item: &SyntaxNode) -> Option<Found> {
    let visible = child(item, "visItem")?;
    let attributes = children(item, "outerAttribute");
    let harmless = attributes.into_iter().all(|a| {
        child(a, "attr").and_then(|attr| leaf(attr, IDENTIFIER)).is_some_and(|n| HARMLESS.contains(&text(n).as_str()))
    });
    if child(visible, "visibility").is_some() || !harmless {
        return None;
    }
    let declaration = visible
        .children
        .iter()
        .find_map(|c| DECLARATIONS.iter().find_map(|kind| find_declared(c, kind)))?;
    let identifier = child(declaration, "identifier")?;
    let spelled = name(identifier);
    let exempt = spelled == "main" || spelled.starts_with('_');
    (!exempt && count_tokens(root, IDENTIFIER, &spelled) == 1).then(|| Found::unsure(identifier.span))
}

/// The declaration of `kind` that `node` is, or that a `struct_` wrapper holds.
fn find_declared<'a>(node: &'a SyntaxNode, kind: &str) -> Option<&'a SyntaxNode> {
    if node.kind == kind {
        return Some(node);
    }
    (node.kind == "struct_").then(|| child(node, kind)).flatten()
}

pub(super) fn unused_imports(root: &SyntaxNode) -> Vec<Found> {
    let mut declarations = Vec::new();
    uses(root, &mut declarations);
    let mut found = Vec::new();
    for declaration in &declarations {
        let private = declaration.children.iter().all(|c| c.kind != "visibility");
        if private && let Some(tree) = child(declaration.declaration, "useTree") {
            let mut imported = Vec::new();
            imports(tree, None, &mut imported);
            for (spelled, place) in imported {
                let elsewhere = count_tokens(root, IDENTIFIER, &spelled)
                    - declarations.iter().map(|d| count_tokens(d.declaration, IDENTIFIER, &spelled)).sum::<usize>();
                let by_method = TRAIT_METHODS
                    .iter()
                    .any(|(t, methods)| *t == spelled && methods.iter().any(|m| count_tokens(root, IDENTIFIER, m) > 0));
                if elsewhere == 0
                    && !by_method
                    && !TRAITS_FOR_METHODS.contains(&spelled.as_str())
                    && !spelled.ends_with("Ext")
                {
                    found.push(unused_import(&spelled, place.span));
                }
            }
        }
    }
    found
}

/// A name that starts with a capital may be a trait that the file uses only through its methods, which no spelling
/// shows; a function or a module has no such use, so only that one is sure.
fn unused_import(spelled: &str, span: Span) -> Found {
    if spelled.starts_with(char::is_lowercase) { Found::sure(span) } else { Found::unsure(span) }
}

/// A `use` declaration with the `visItem` that holds it.
struct Use<'a> {
    declaration: &'a SyntaxNode,
    children: &'a [SyntaxNode],
}

fn uses<'a>(node: &'a SyntaxNode, found: &mut Vec<Use<'a>>) {
    if node.kind == "visItem"
        && let Some(declaration) = child(node, "useDeclaration")
    {
        found.push(Use { declaration, children: &node.children });
    }
    node.children.iter().for_each(|c| uses(c, found));
}

/// The names that `tree` brings in, each with the node that spells it; `parent` is the last segment of the path
/// that holds a group, which `self` stands for.
fn imports<'a>(tree: &'a SyntaxNode, parent: Option<String>, found: &mut Vec<(String, &'a SyntaxNode)>) {
    let segments: Vec<&SyntaxNode> = child(tree, "simplePath").map(|p| children(p, "simplePathSegment").collect()).unwrap_or_default();
    let last = segments.last().map(|s| text(s));
    if tree.children.iter().any(|c| c.kind == "'*'") {
        return;
    }
    let groups: Vec<&SyntaxNode> = children(tree, "useTree").collect();
    if !groups.is_empty() {
        groups.into_iter().for_each(|g| imports(g, last.clone().or_else(|| parent.clone()), found));
        return;
    }
    let renamed = tree.children.iter().any(|c| c.kind == "'as'");
    let spelled = if renamed {
        child(tree, "identifier").map(name)
    } else if last.as_deref() == Some("self") {
        parent
    } else {
        last
    };
    if let Some(spelled) = spelled.filter(|s| !matches!(s.as_str(), "crate" | "super")) {
        found.push((spelled, tree));
    }
}
