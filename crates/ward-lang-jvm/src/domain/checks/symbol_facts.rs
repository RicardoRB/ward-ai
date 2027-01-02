//! What the symbol rules read from one Java class: its methods with their modifiers, parameters and
//! bodies, its fields, and the names a body mentions. Nothing is resolved outside the file.
use crate::domain::checks::jnodes::{kids, members_of, name, type_text};
use crate::domain::checks::members::METHOD;
use crate::domain::checks::finder_checks::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

/// The kinds of type declaration whose members the symbol rules read.
pub(super) const TYPE_KINDS: [&str; 4] = [
    "classDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "interfaceDeclaration",
];

/// A parameter: its written type, `...` appended for variable arity, and its name.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct Param {
    pub ty: String,
    pub name: String,
}

/// A method of a class with what the rules ask about it.
pub(super) struct Method<'a> {
    pub decl: &'a SyntaxNode,
    pub name: String,
    pub mods: Vec<String>,
    pub params: Vec<Param>,
    pub body: Option<&'a SyntaxNode>,
}

impl Method<'_> {
    pub fn has(&self, modifier: &str) -> bool {
        self.mods.iter().any(|m| m == modifier)
    }

    pub fn annotated(&self) -> bool {
        self.mods.iter().any(|m| m.starts_with('@'))
    }

    pub fn identifier(&self) -> &SyntaxNode {
        self.decl.child("identifier").unwrap_or(self.decl)
    }
}

/// The modifier and annotation texts of a member holder.
pub(super) fn modifier_texts(holder: &SyntaxNode) -> Vec<String> {
    kids(holder, "modifier").into_iter().map(text).collect()
}

/// The parameters of a method or constructor.
pub(super) fn params(decl: &SyntaxNode) -> Vec<Param> {
    let Some(list) = decl.child("formalParameters") else {
        return Vec::new();
    };
    all_descendants(list)
        .into_iter()
        .filter(|n| n.kind == "formalParameter")
        .map(|p| {
            let varargs = if p.children.iter().any(|c| c.kind == "'...'") { "..." } else { "" };
            Param {
                ty: format!("{}{varargs}", p.child("typeType").map(type_text).unwrap_or_default()),
                name: p.child("variableDeclaratorId").map(name).unwrap_or_default(),
            }
        })
        .collect()
}

/// The methods a type declares, in source order.
pub(super) fn methods(class: &SyntaxNode) -> Vec<Method<'_>> {
    members_of(class)
        .into_iter()
        .filter(|m| m.node.kind == METHOD)
        .map(|m| Method {
            decl: m.node,
            name: name(m.node),
            mods: modifier_texts(m.holder),
            params: params(m.node),
            body: m.node.child("methodBody").and_then(|b| b.child("block")),
        })
        .collect()
}

/// The names of the fields a type declares, with whether each is static.
pub(super) fn fields(class: &SyntaxNode) -> Vec<(String, bool, &SyntaxNode)> {
    let mut found = Vec::new();
    for member in members_of(class).into_iter().filter(|m| m.node.kind == "fieldDeclaration") {
        let is_static = modifier_texts(member.holder).iter().any(|m| m == "static");
        for id in all_descendants(member.node).into_iter().filter(|n| n.kind == "variableDeclaratorId") {
            found.push((name(id), is_static, id));
        }
    }
    found
}

/// The simple name a type text ends in, without type arguments.
pub(super) fn simple(written: &str) -> &str {
    let bare = written.split('<').next().unwrap_or(written);
    bare.rsplit('.').next().unwrap_or(bare)
}

/// The type a class extends, written without type arguments.
pub(super) fn extends(class: &SyntaxNode) -> Option<String> {
    let at = class.children.iter().position(|c| c.kind == "'extends'")?;
    class.children.get(at + 1).filter(|c| c.kind == "typeType").map(|t| simple(&type_text(t)).to_owned())
}

/// Every type declaration of a file with its name.
pub(super) fn types(root: &SyntaxNode) -> Vec<(&SyntaxNode, String)> {
    visits(root, &|k| TYPE_KINDS.contains(&k)).into_iter().map(|v| (v.node, name(v.node))).collect()
}

/// The class of this file called `wanted`, when exactly one type has that name.
pub(super) fn declared<'a>(all: &[(&'a SyntaxNode, String)], wanted: &str) -> Option<&'a SyntaxNode> {
    let mut found = all.iter().filter(|(_, n)| n == wanted);
    let first = found.next()?;
    found.next().is_none().then_some(first.0)
}

/// The text of every identifier under a node.
pub(super) fn identifier_texts(node: &SyntaxNode) -> Vec<String> {
    all_descendants(node).into_iter().filter(|n| n.kind == "identifier").map(text).collect()
}
