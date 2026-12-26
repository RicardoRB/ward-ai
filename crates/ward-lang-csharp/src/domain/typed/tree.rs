//! The type declarations of a C# tree with their members and modifiers, as the typed rules read
//! them. Nothing here resolves a name: the rules ask the type facts for that.

use crate::domain::syntax::{child, children, name_text, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The kinds of node that declare a type.
const DECLARATIONS: [&str; 7] = [
    "union_declaration",
    "class_declaration",
    "struct_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
    "delegate_declaration",
];

/// A type declaration found in a tree.
pub(crate) struct TypeDecl<'a> {
    /// The `class_declaration`, `struct_declaration`, ... node.
    pub node: &'a SyntaxNode,
    pub name: String,
    pub mods: BTreeSet<String>,
    /// Whether every type from the namespace down to this one is `public` or `protected`.
    pub externally_visible: bool,
    pub members: Vec<Member<'a>>,
    /// The attribute lists written before the declaration, on the declaration or on the node that wraps it.
    pub attributes: Vec<&'a SyntaxNode>,
}

/// A member of a type.
pub(crate) struct Member<'a> {
    pub mods: BTreeSet<String>,
    /// The `method_declaration`, `property_declaration`, ... node.
    pub body: &'a SyntaxNode,
    /// The `member_declaration` node that holds the attributes, the modifiers and `body`.
    pub declaration: &'a SyntaxNode,
    /// Whether the member has an attribute list.
    pub attributed: bool,
}

/// The modifier words of a `type_declaration` or `member_declaration`.
fn modifiers(node: &SyntaxNode) -> BTreeSet<String> {
    children(node, "modifier").map(text).collect()
}

fn is_visible(mods: &BTreeSet<String>) -> bool {
    mods.contains("public") || mods.contains("protected")
}

fn members_of(node: &SyntaxNode) -> Vec<Member<'_>> {
    node.children
        .iter()
        .filter(|c| c.kind.ends_with("_body"))
        .flat_map(|body| children(body, "member_declaration"))
        .filter_map(|member| Some(Member { mods: modifiers(member), declaration: member, attributed: member.children.iter().any(|c| c.kind.contains("attribute")), body: member.children.iter().find(|c| c.kind == "member_body")?.children.first()? }))
        .collect()
}

/// The classes and structs declared in `root`, outer types before the types nested in them.
pub(crate) fn class_and_struct_declarations(root: &SyntaxNode) -> Vec<TypeDecl<'_>> {
    let mut found = type_declarations(root);
    found.retain(|d| matches!(d.node.kind.as_str(), "class_declaration" | "struct_declaration"));
    found
}

/// Every type declared in `root`, outer types before the types nested in them.
pub(crate) fn type_declarations(root: &SyntaxNode) -> Vec<TypeDecl<'_>> {
    let mut found = Vec::new();
    collect(root, None, &mut found);
    found
}

fn collect<'a>(node: &'a SyntaxNode, outer: Option<bool>, found: &mut Vec<TypeDecl<'a>>) {
    let wrapper = matches!(node.kind.as_str(), "type_declaration" | "member_declaration");
    let declared = wrapper.then(|| descendant_declaration(node)).flatten();
    let Some(declaration) = declared else {
        return node.children.iter().for_each(|c| collect(c, outer, found));
    };
    let mods = modifiers(node);
    let visible = outer.unwrap_or(true) && is_visible(&mods);
    found.push(TypeDecl { node: declaration, name: name_text(declaration), mods, externally_visible: visible, members: members_of(declaration), attributes: node.children.iter().chain(&declaration.children).filter(|c| c.kind.contains("attribute")).collect() });
    for body in declaration.children.iter().filter(|c| c.kind.ends_with("_body")) {
        body.children.iter().for_each(|c| collect(c, Some(visible), found));
    }
}

/// The declaration a `type_declaration` or a `member_declaration` holds, when it holds one.
fn descendant_declaration(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let body = if node.kind == "type_declaration" { child(node, "type_declaration_body")? } else { child(child(node, "member_body")?, "type_declaration_body")? };
    body.children.iter().find(|c| DECLARATIONS.contains(&c.kind.as_str()))
}

/// The node kinds that start a body of its own: what a closure or local function runs later.
pub(crate) const DEFERRED: [&str; 3] = ["lambda_expression", "anonymous_method_expression", "local_function_declaration"];

impl TypeDecl<'_> {
    /// The span of the name of the type, or of the whole declaration when it has none.
    pub(crate) fn name_span(&self) -> ward_analysis_api::domain::ir::Span {
        child(self.node, "identifier").map_or(self.node.span, |name| name.span)
    }
}

/// Whether an ancestor of the type has the library or project name `name`.
pub(crate) fn has_ancestor(members: &ward_analysis_api::domain::types::TypeMembers, name: &str) -> bool {
    members.ancestors.iter().any(|a| a.name == name)
}
