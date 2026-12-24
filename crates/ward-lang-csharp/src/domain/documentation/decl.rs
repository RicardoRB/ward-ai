//! The declarations of a C# file with the documentation comments before them.

use super::doc::{Doc, is_documentation};
use crate::domain::syntax::{child, children, name_text, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// Where a declaration sits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Namespace,
    Class,
    Interface,
    Enum,
}

/// A declaration: a type, a member or an enum member.
pub(super) struct Decl<'a> {
    /// The node that starts with the attributes and modifiers; findings sit here.
    pub(super) wrapper: &'a SyntaxNode,
    /// The node of the kind of declaration: `method_declaration`, `class_declaration` and so on.
    pub(super) core: &'a SyntaxNode,
    pub(super) modifiers: Vec<&'a str>,
    pub(super) place: Place,
    /// Whether code outside the assembly, or a derived type, can name it: no `private` on it or on
    /// a type around it.
    pub(super) exposed: bool,
    /// Whether the type around it lists a base type or is partial, so a part elsewhere may.
    pub(super) inherits: bool,
    pub(super) docs: Vec<&'a SyntaxNode>,
    /// The names of the types around it, joined with dots; empty at the top of a file.
    pub(super) owner: String,
}

/// What a scan carries down into the body of a type.
#[derive(Clone)]
struct Scope {
    place: Place,
    exposed: bool,
    inherits: bool,
    owner: String,
}

impl<'a> Decl<'a> {
    pub(super) fn kind(&self) -> &str {
        &self.core.kind
    }

    pub(super) fn has_modifier(&self, modifier: &str) -> bool {
        self.modifiers.contains(&modifier)
    }

    /// The documentation before the declaration.
    pub(super) fn documentation(&self) -> Option<Doc<'a>> {
        Doc::read(&self.docs)
    }

    /// Whether the declaration is a type: a class, struct, interface, enum, record or delegate.
    pub(super) fn is_type(&self) -> bool {
        matches!(
            self.kind(),
            "class_declaration"
                | "struct_declaration"
                | "union_declaration"
                | "interface_declaration"
                | "enum_declaration"
                | "record_declaration"
                | "delegate_declaration"
        )
    }

    /// The name of a type, or empty.
    pub(super) fn type_name(&self) -> String {
        name_text(self.core)
    }

    /// The names of the parameters of a method, constructor, indexer, operator, delegate or record.
    pub(super) fn parameters(&self) -> Vec<String> {
        let list = child(self.core, "parameter_list")
            .or_else(|| child(self.core, "primary_parameters").and_then(|p| child(p, "parameter_list")));
        list.map(|list| children(list, "parameter").map(name_text).collect()).unwrap_or_default()
    }

    /// The names of the type parameters of a type, method or delegate.
    pub(super) fn type_parameters(&self) -> Vec<String> {
        if let Some(list) = child(self.core, "type_parameter_list") {
            return children(list, "type_parameter_declaration")
                .filter_map(|declaration| child(declaration, "type_parameter"))
                .map(name_text)
                .collect();
        }
        child(self.core, "member_name")
            .and_then(|name| child(name, "type_argument_list"))
            .map(|list| children(list, "type_argument").map(text).collect())
            .unwrap_or_default()
    }

    /// The text of the return type of a method or delegate.
    pub(super) fn return_type(&self) -> Option<String> {
        child(self.core, "return_type").map(text)
    }
}

/// Every declaration of a file, in source order, with its documentation comments.
pub(super) fn declarations(root: &SyntaxNode) -> Vec<Decl<'_>> {
    let mut found = Vec::new();
    let scope = Scope { place: Place::Namespace, exposed: true, inherits: false, owner: String::new() };
    if let Some(unit) = child(root, "compilation_unit") {
        // Comments at the very top of the file stand before the whole unit, not inside it.
        let leading = root.children.iter().filter(|node| is_documentation(node)).collect();
        scan(unit, &scope, leading, &mut found);
    }
    found
}

/// Walks the children of a namespace or a type body, gathering the documentation comments that
/// stand before each declaration; `docs` holds the ones that came before the first child.
fn scan<'a>(parent: &'a SyntaxNode, scope: &Scope, mut docs: Vec<&'a SyntaxNode>, found: &mut Vec<Decl<'a>>) {
    for node in &parent.children {
        match node.kind.as_str() {
            "comment" => {
                if is_documentation(node) {
                    docs.push(node);
                }
            }
            "namespace_member_declaration" | "member_declaration" | "enum_member_declaration" => {
                declare(node, std::mem::take(&mut docs), scope, found);
            }
            _ => docs.clear(),
        }
    }
}

fn declare<'a>(wrapper: &'a SyntaxNode, docs: Vec<&'a SyntaxNode>, scope: &Scope, found: &mut Vec<Decl<'a>>) {
    if let Some(namespace) = child(wrapper, "namespace_declaration") {
        if let Some(body) = child(namespace, "namespace_body") {
            scan(body, scope, Vec::new(), found);
        }
        return;
    }
    let Some((holder, core)) = locate(wrapper) else {
        return;
    };
    let modifiers: Vec<&str> = children(holder, "modifier").filter_map(|m| m.children.first()).map(token).collect();
    let exposed = scope.exposed && is_exposed(&modifiers, scope.place);
    let owner = scope.owner.clone();
    let decl = Decl { wrapper, core, modifiers, place: scope.place, exposed, inherits: scope.inherits, docs, owner };
    let inherits = child(core, "class_base").is_some() || decl.has_modifier("partial");
    let inside = Scope { place: place_of(core), exposed, inherits, owner: format!("{}.{}", scope.owner, name_text(core)) };
    let body = child(core, "class_body").or_else(|| child(core, "enum_body"));
    found.push(decl);
    if let Some(body) = body {
        scan(body, &inside, Vec::new(), found);
    }
}

/// The node that holds the modifiers of a declaration, and the node of its kind.
fn locate(wrapper: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match wrapper.kind.as_str() {
        "enum_member_declaration" => Some((wrapper, wrapper)),
        "namespace_member_declaration" => {
            let declaration = child(wrapper, "type_declaration")?;
            Some((declaration, child(declaration, "type_declaration_body")?.children.first()?))
        }
        _ => {
            let body = child(wrapper, "member_body")?;
            let core = match child(body, "type_declaration_body") {
                Some(types) => types.children.first()?,
                None => body.children.first()?,
            };
            Some((wrapper, core))
        }
    }
}

fn place_of(core: &SyntaxNode) -> Place {
    match core.kind.as_str() {
        "interface_declaration" => Place::Interface,
        "enum_declaration" => Place::Enum,
        _ => Place::Class,
    }
}

fn token(node: &SyntaxNode) -> &str {
    node.fields.get("text").map_or("", String::as_str)
}

/// Whether a declaration with `modifiers` is reachable from outside its own type or assembly.
fn is_exposed(modifiers: &[&str], place: Place) -> bool {
    let has = |m: &str| modifiers.contains(&m);
    if has("private") || has("file") {
        return false;
    }
    if has("public") || has("protected") || has("internal") {
        return true;
    }
    place != Place::Class
}
