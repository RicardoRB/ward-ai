//! The types a file declares, their members and whether each is visible outside the assembly, read
//! from the syntax tree alone: a type is visible when it and every type around it is `public`, or
//! (for a nested type) `protected`. The design rules share this reading.

use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// A type declaration: the node of its kind (`class_declaration`, `enum_declaration`, ...).
pub struct Declared<'a> {
    pub decl: &'a SyntaxNode,
    /// The node that carries the attributes and the modifiers.
    pub holder: &'a SyntaxNode,
    pub modifiers: Vec<String>,
    pub visible: bool,
}

/// A member of a class, struct or interface; `body` is the declaration inside its `member_body`.
pub struct Member<'a> {
    pub holder: &'a SyntaxNode,
    pub body: &'a SyntaxNode,
    pub modifiers: Vec<String>,
    pub visible: bool,
}

impl Member<'_> {
    #[must_use]
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.iter().any(|m| m == modifier)
    }
}

impl Declared<'_> {
    #[must_use]
    pub fn has(&self, modifier: &str) -> bool {
        self.modifiers.iter().any(|m| m == modifier)
    }

    /// Whether the type lists a base class or interfaces: a member it declares may implement one,
    /// and its name and parameters are then set by the interface.
    #[must_use]
    pub fn has_base_list(&self) -> bool {
        child(self.decl, "class_base").is_some()
    }

    #[must_use]
    pub fn name(&self) -> String {
        name_text(self.decl)
    }

    /// Whether an attribute of the type is called one of `names`.
    #[must_use]
    pub fn has_attribute(&self, names: &[&str]) -> bool {
        attribute_names(self.holder).iter().any(|a| names.contains(&a.as_str()))
    }
}

/// The modifier keywords of a declaration, in source order.
#[must_use]
pub fn modifiers(holder: &SyntaxNode) -> Vec<String> {
    children(holder, "modifier").map(text).collect()
}

/// The names of the attributes of a declaration.
#[must_use]
pub fn attribute_names(holder: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    if let Some(attributes) = child(holder, "attributes") {
        names_under(attributes, &mut found);
    }
    found
}

fn names_under(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == "attribute_name" {
        found.push(text(node));
    } else {
        node.children.iter().for_each(|c| names_under(c, found));
    }
}

fn is_visible(modifiers: &[String], top_level: bool) -> bool {
    let has = |name: &str| modifiers.iter().any(|m| m == name);
    if has("private") {
        return false;
    }
    has("public") || (!top_level && has("protected"))
}

/// Every type declaration of the tree, outer types before the types nested in them.
#[must_use]
pub fn declared_types(root: &SyntaxNode) -> Vec<Declared<'_>> {
    let mut out = Vec::new();
    walk(root, true, &mut out);
    out
}

fn type_body(holder: &SyntaxNode) -> Option<&SyntaxNode> {
    match holder.kind.as_str() {
        "type_declaration" => child(holder, "type_declaration_body"),
        "member_declaration" => child(holder, "member_body").and_then(|b| child(b, "type_declaration_body")),
        _ => None,
    }
}

fn walk<'a>(node: &'a SyntaxNode, enclosing_visible: bool, out: &mut Vec<Declared<'a>>) {
    if let Some(decl) = type_body(node).and_then(|body| body.children.first()) {
        let mods = modifiers(node);
        let visible = enclosing_visible && is_visible(&mods, node.kind == "type_declaration");
        out.push(Declared { decl, holder: node, modifiers: mods, visible });
        decl.children.iter().for_each(|c| walk(c, visible, out));
        return;
    }
    node.children.iter().for_each(|c| walk(c, enclosing_visible, out));
}

/// The members declared in the body of `declared`; the members of an interface are public.
#[must_use]
pub fn members<'a>(declared: &Declared<'a>) -> Vec<Member<'a>> {
    let interface = declared.decl.kind == "interface_declaration";
    let Some(body) = child(declared.decl, "class_body").or_else(|| child(declared.decl, "interface_body")) else {
        return Vec::new();
    };
    children(body, "member_declaration")
        .filter_map(|holder| {
            let inner = child(holder, "member_body")?.children.first()?;
            let modifiers = modifiers(holder);
            let own = if interface { !modifiers.iter().any(|m| m == "private") } else { is_visible(&modifiers, false) };
            Some(Member { holder, body: inner, modifiers, visible: declared.visible && own })
        })
        .collect()
}
