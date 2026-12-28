//! What the bodies of the files do with the types the project declares: where an instance can be
//! made of one, and whether the assembly shows its internals. Only names are kept, so the result
//! of a file changes only when one of these facts does.

use crate::domain::syntax::{child, children, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The facts of one file, or of every file of the project joined, read from the bodies.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Usage {
    /// The names written where an instance of a type can be made: after `new`, in `typeof`, as a
    /// type argument, or as the type a `new()` takes from the declaration it initializes.
    pub constructed: BTreeSet<String>,
    /// Whether a `new()` takes a type that the context of the expression does not state.
    pub open_new: bool,
    /// The names written in type syntax anywhere: a `new()` whose type is not stated can only make
    /// a type that is named somewhere.
    pub mentioned: BTreeSet<String>,
    /// Whether an assembly attribute shows the internals to another assembly.
    pub internals_visible: bool,
}

impl Usage {
    /// Whether an instance of the type with the simple name `name` may be made somewhere.
    pub fn may_construct(&self, name: &str) -> bool {
        self.constructed.contains(name) || self.open_new && self.mentioned.contains(name)
    }

    /// Adds the facts of another file.
    pub fn merge(&mut self, other: Self) {
        let Self { constructed, open_new, mentioned, internals_visible } = other;
        self.constructed.extend(constructed);
        self.open_new |= open_new;
        self.mentioned.extend(mentioned);
        self.internals_visible |= internals_visible;
    }

    /// Reads the tree of one file.
    pub fn read_file(&mut self, tree: &SyntaxNode) {
        let mut stated = BTreeSet::new();
        self.visit(tree, &mut stated);
    }

    fn visit(&mut self, node: &SyntaxNode, stated: &mut BTreeSet<usize>) {
        match node.kind.as_str() {
            "object_creation_expression" => self.creation(node, stated),
            "typeof_expression" | "type_argument_list" => self.names(node),
            "namespace_or_type_name" => self.mentioned.extend(children(node, "identifier").map(text)),
            "global_attribute_section" => self.assembly_attribute(node),
            "local_variable_declaration" | "field_declaration" | "property_declaration" => self.declaration(node, stated),
            _ => {}
        }
        for inner in &node.children {
            self.visit(inner, stated);
        }
    }

    fn names(&mut self, node: &SyntaxNode) {
        if node.kind == "identifier" {
            self.constructed.insert(text(node));
        }
        for inner in &node.children {
            self.names(inner);
        }
    }

    fn creation(&mut self, node: &SyntaxNode, stated: &BTreeSet<usize>) {
        match child(node, "type_") {
            Some(written) => self.names(written),
            None => self.open_new |= !stated.contains(&node.span.start_offset()),
        }
    }

    /// A declaration that writes its type says the type of a `new()` that is its whole initializer.
    fn declaration(&mut self, node: &SyntaxNode, stated: &mut BTreeSet<usize>) {
        let written = child(node, "type_").or_else(|| child(node, "local_variable_type").and_then(|t| child(t, "type_")));
        let Some(written) = written else { return };
        let mut found = Vec::new();
        initializers(node, &mut found);
        for creation in found {
            stated.insert(creation.span.start_offset());
            self.names(written);
        }
    }

    fn assembly_attribute(&mut self, section: &SyntaxNode) {
        let named = children(section, "attribute_list").flat_map(|list| children(list, "attribute")).filter_map(|attribute| child(attribute, "attribute_name"));
        self.internals_visible |= named.map(text).any(|written| written.trim_end_matches("Attribute").ends_with("InternalsVisibleTo"));
    }
}

/// The `new()` expressions that are a whole initializer below `node`, not entering other declarations.
fn initializers<'n>(node: &'n SyntaxNode, found: &mut Vec<&'n SyntaxNode>) {
    for inner in &node.children {
        if matches!(inner.kind.as_str(), "variable_initializer" | "local_variable_initializer") || (node.kind == "property_body" && inner.kind == "expression") {
            if let Some(creation) = whole(inner) {
                found.push(creation);
            }
        } else if (inner.kind == "property_body" || !inner.kind.ends_with("_body")) && inner.kind != "block" {
            initializers(inner, found);
        }
    }
}

/// The target-typed `new()` that `node` is, through the wrappers of an expression.
fn whole(node: &SyntaxNode) -> Option<&SyntaxNode> {
    if node.kind == "object_creation_expression" {
        return child(node, "type_").is_none().then_some(node);
    }
    match node.children.as_slice() {
        [only] => whole(only),
        _ => None,
    }
}
