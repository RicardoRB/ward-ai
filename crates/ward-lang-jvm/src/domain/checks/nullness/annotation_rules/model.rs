//! The declarations of one Java file as the nullness checks read them: types, their fields and
//! methods, and which of those are annotated as nullable. Everything is read from the syntax of
//! the one file, so a declaration in another file is unknown and a check reports nothing about it.
use std::cell::OnceCell;
use crate::domain::checks::jnodes::imported;
use crate::domain::checks::nullness::nullness_markers::TYPE_USE;
use crate::domain::checks::scope::foreign_annotation;
use super::members;
use super::syntax::{self, Notes, TYPES, annotations, first, simple_name};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

/// A type declaration with the members the checks read.
pub(super) struct Type<'a> {
    pub name: String,
    pub node: &'a SyntaxNode,
    pub marked: bool,
    pub supertypes: Vec<String>,
    pub fields: Vec<Field<'a>>,
    pub methods: Vec<Method<'a>>,
    pub initializers: Vec<&'a SyntaxNode>,
    pub annotations: BTreeSet<String>,
    /// Whether the file imports a type-use `Nullable`, which before an array marks its elements.
    pub type_use: bool,
    /// What the methods of the type give every one of them, read when the first one asks.
    pub shared: OnceCell<Shared>,
}

/// What every method of a type sees of the others.
pub(super) struct Shared {
    /// The names of the methods annotated to return null.
    pub nullable_calls: BTreeSet<String>,
    /// Each method without parameters that only returns a field, as that field and the call of it.
    pub getters: Vec<(String, String)>,
    /// What [`super::null_kept::kept`] reads from the methods.
    pub kept: BTreeMap<(String, usize), Vec<usize>>,
}

/// A field declarator.
pub(super) struct Field<'a> {
    pub name: String,
    pub node: &'a SyntaxNode,
    pub notes: Notes<'a>,
    pub init: bool,
    pub is_static: bool,
    pub type_node: &'a SyntaxNode,
}

impl Field<'_> {
    /// Whether the declared type is a primitive.
    pub fn primitive(&self) -> bool {
        syntax::is_primitive(self.type_node)
    }

    /// Whether the declared type is an array.
    pub fn array(&self) -> bool {
        syntax::is_array(self.type_node)
    }
}

/// What a method returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Returns {
    /// A constructor or a void method.
    Nothing,
    /// A reference type.
    Reference,
    /// A primitive type.
    Primitive,
}

/// A method or constructor.
pub(super) struct Method<'a> {
    pub name: String,
    pub node: &'a SyntaxNode,
    pub body: Option<&'a SyntaxNode>,
    pub params: Vec<Param<'a>>,
    pub notes: Notes<'a>,
    pub constructor: bool,
    pub returns: Returns,
    pub is_private: bool,
}

/// A formal parameter.
pub(super) struct Param<'a> {
    pub name: String,
    pub node: &'a SyntaxNode,
    pub notes: Notes<'a>,
    pub primitive: bool,
    pub varargs: bool,
}

/// The enum and record declarations, read when they are members of another type.
const MEMBER_TYPES: [&str; 2] = ["enumDeclaration", "recordDeclaration"];
const BODIES: [&str; 4] = ["classBody", "interfaceBody", "enumBodyDeclarations", "recordBody"];

/// Whether the node is a type whose members are its own.
fn is_type_kind(kind: &str) -> bool {
    TYPES.contains(&kind) || MEMBER_TYPES.contains(&kind)
}

/// Whether the visited node is read as a type: a class or interface anywhere, or an enum or record
/// that is a member of a type.
fn is_read(visit: &Visit<'_>) -> bool {
    TYPES.contains(&visit.node.kind.as_str())
        || visit
            .ancestors
            .last()
            .is_some_and(|parent| parent.kind.ends_with("emberDeclaration"))
}

/// The types of the file, outer types before the types nested in them; `package_marked` tells
/// whether the package's `package-info.java` marks it `@NullMarked`.
pub(super) fn types(root: &SyntaxNode, package_marked: bool) -> Vec<Type<'_>> {
    let default_marked = package_marked || marked_package(root);
    let imports = imported(root);
    let type_use = TYPE_USE.iter().any(|name| imports.contains(*name));
    visits(root, &is_type_kind)
        .iter()
        .filter(|visit| is_read(visit))
        .map(|visit| Type {
            type_use,
            ..type_of(visit, default_marked)
        })
        .collect()
}

fn type_of<'a>(visit: &Visit<'a>, default_marked: bool) -> Type<'a> {
    let node = visit.node;
    let mut fields = Vec::new();
    let mut methods = Vec::new();
    let mut initializers = Vec::new();
    for body in &node.children {
        if BODIES.contains(&body.kind.as_str()) {
            for member in &body.children {
                members::read(member, &mut fields, &mut methods, &mut initializers);
            }
        }
    }
    Type {
        name: first(node, "identifier").map(text).unwrap_or_default(),
        node,
        marked: marked(visit, default_marked),
        supertypes: supertypes(node),
        fields,
        methods,
        initializers,
        annotations: held(&visit.chain(), visit.chain().len() - 1)
            .iter()
            .filter(|note| !foreign_annotation(visit.chain()[0], &text(note)))
            .map(|note| simple_name(note))
            .collect(),
        type_use: false,
        shared: OnceCell::new(),
    }
}

/// The annotations before the type at `index` of `chain`, kept in its wrapper or body entry.
pub(super) fn held<'a>(chain: &[&'a SyntaxNode], index: usize) -> Vec<&'a SyntaxNode> {
    if index == 0 {
        return Vec::new();
    }
    let wrapper = chain[index - 1];
    if wrapper.kind == "memberDeclaration" && index > 1 {
        annotations(chain[index - 2])
    } else {
        annotations(wrapper)
    }
}

/// Whether the type is `@NullMarked`: the nearest of `@NullMarked` and `@NullUnmarked` on the type
/// or a type around it decides, else the package default.
fn marked(visit: &Visit<'_>, default_marked: bool) -> bool {
    let chain = visit.chain();
    for index in (1..chain.len()).rev() {
        if !is_type_kind(&chain[index].kind) {
            continue;
        }
        let notes = held(&chain, index);
        if names_note(&notes, "NullUnmarked") {
            return false;
        }
        if names_note(&notes, "NullMarked") {
            return true;
        }
    }
    default_marked
}

fn names_note(notes: &[&SyntaxNode], name: &str) -> bool {
    notes.iter().any(|note| simple_name(note) == name)
}

fn marked_package(root: &SyntaxNode) -> bool {
    visits(root, &|kind| kind == "packageDeclaration")
        .iter()
        .any(|visit| names_note(&annotations(visit.node), "NullMarked"))
}

fn supertypes(node: &SyntaxNode) -> Vec<String> {
    let mut names = Vec::new();
    for (index, child) in node.children.iter().enumerate() {
        let listed = child.kind == "typeList" || child.kind == "typeType";
        if !listed || index == 0 {
            continue;
        }
        let previous = text(&node.children[index - 1]);
        if previous == "extends" || previous == "implements" {
            names.extend(
                visits(child, &|kind| kind == "classType")
                    .iter()
                    .map(|visit| syntax::base_name(visit.node)),
            );
        }
    }
    names
}
