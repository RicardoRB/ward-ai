//! The fields of one class and how its members use them, in source order.
//!
//! A name counts as a field access when it is `x` or `this.x` for a field `x` of the class and no
//! parameter or local variable of the member is also named `x`. The value of an assignment is read
//! before its target is written, and a compound assignment or an increment reads before it writes.
use crate::domain::checks::jnodes::kid;
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::scope::foreign_annotation;
use crate::domain::checks::members::{self, FIELD};
use crate::domain::checks::finder_checks::{all_descendants, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";
const THIS: &str = "this.";
const NULL: &str = "null";
const STEPS: [&str; 2] = ["'++'", "'--'"];
const HOLDERS: [&str; 3] = ["modifier", "classOrInterfaceModifier", "variableModifier"];
const CONSTRUCTORS: [&str; 7] = [
    "AllArgsConstructor",
    "RequiredArgsConstructor",
    "NoArgsConstructor",
    "Data",
    "Value",
    "Builder",
    "SuperBuilder",
];
const WRITERS: [&str; 8] = [
    "AllArgsConstructor",
    "RequiredArgsConstructor",
    "Data",
    "Value",
    "Builder",
    "SuperBuilder",
    "Setter",
    "With",
];
const READERS: [&str; 5] = ["Getter", "Data", "Value", "ToString", "EqualsAndHashCode"];

/// What a member of the class is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberKind {
    /// A constructor that does not start with `this(...)`.
    Constructor,
    /// A constructor that delegates to another constructor.
    DelegatingConstructor,
    /// An instance or static initializer block.
    Initializer,
    /// Any other member.
    Other,
}

/// How an access uses a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    /// The value is read.
    Read,
    /// The literal `null` is assigned.
    WriteNull,
    /// Another value is assigned.
    Write,
}

/// What a field is initialized with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Initializer {
    /// Nothing.
    Missing,
    /// The literal `null`.
    Null,
    /// Another value.
    Value,
}

impl Initializer {
    /// Whether the field is initialized at all.
    #[must_use]
    pub fn is_set(self) -> bool {
        self != Self::Missing
    }
}

/// One field declarator of the class.
pub struct Field<'a> {
    /// The name.
    pub name: String,
    /// The declarator node.
    pub declarator: &'a SyntaxNode,
    /// What initializes it.
    pub initializer: Initializer,
    /// Whether it is private.
    pub is_private: bool,
    /// Whether it is static.
    pub is_static: bool,
    /// The modifiers as written.
    pub modifiers: Vec<String>,
    /// Whether an annotation marks it.
    pub annotated: bool,
}

/// One use of a field.
pub struct Access<'a> {
    /// The name of the field.
    pub field: String,
    /// The node of the access.
    pub node: &'a SyntaxNode,
    /// How the field is used.
    pub usage: Use,
    /// Whether a member of the value is selected, as in `x.size()`.
    pub dereferenced: bool,
    /// Whether the access sits in a lambda or an anonymous class, which runs later.
    pub deferred: bool,
}

/// The accesses of one member, in source order; `name` is that of a method, else empty.
pub struct MemberUse<'a> {
    /// What the member is.
    pub kind: MemberKind,
    /// The method name.
    pub name: String,
    /// The accesses.
    pub accesses: Vec<Access<'a>>,
}

/// The fields and member uses of a class.
pub struct FieldAccesses<'a> {
    /// The fields, in source order.
    pub fields: Vec<Field<'a>>,
    /// The members, in source order.
    pub members: Vec<MemberUse<'a>>,
}

impl<'a> FieldAccesses<'a> {
    /// Every access to `name`, in source order across the members.
    pub fn accesses_to(&self, name: &str) -> Vec<&Access<'a>> {
        self.members
            .iter()
            .flat_map(|m| m.accesses.iter())
            .filter(|a| a.field == name)
            .collect()
    }

    /// Adds the writes `x.name = v`, `x.name += v` and `x.name++` that code of `scope` outside
    /// `class` makes to a field of `class`; the enclosing class and its other nested classes can
    /// write the private fields of `class`. A write is matched by field name, as `other_instance`
    /// does.
    #[must_use]
    pub fn with_outside_writes(mut self, scope: &'a SyntaxNode, class: &SyntaxNode) -> Self {
        let names: BTreeSet<&str> = self.fields.iter().map(|f| f.name.as_str()).collect();
        let outside = |n: &SyntaxNode| {
            n.span.start_offset() < class.span.start_offset()
                || n.span.end_offset() > class.span.end_offset()
        };
        let accesses: Vec<Access<'a>> = all_descendants(scope)
            .into_iter()
            .filter(|n| outside(n))
            .filter_map(|n| {
                if is_assignment(n) {
                    Some((&n.children[0], write_use(&n.children[2])))
                } else if is_step(n) {
                    n.children
                        .iter()
                        .find(|c| c.kind == EXPRESSION)
                        .map(|operand| (operand, Use::Write))
                } else {
                    None
                }
            })
            .filter_map(|(target, usage)| {
                let written = text(target);
                let (qualifier, field) = written.rsplit_once('.')?;
                (qualifier != "this" && names.contains(field))
                    .then(|| access(field.to_owned(), target, usage, false))
            })
            .collect();
        if !accesses.is_empty() {
            self.members.push(MemberUse {
                kind: MemberKind::Other,
                name: String::new(),
                accesses,
            });
        }
        self
    }

    /// Reads the fields and the accesses of `class`.
    pub fn of(class: &'a SyntaxNode) -> Self {
        let Some(body) = members::body(class) else {
            return Self {
                fields: Vec::new(),
                members: Vec::new(),
            };
        };
        let declarations = members::members(body);
        let fields: Vec<Field<'a>> = declarations.iter().flat_map(|d| fields_of(d)).collect();
        let names: BTreeSet<String> = fields.iter().map(|f| f.name.clone()).collect();
        let uses = declarations.iter().map(|d| member(d, &names)).collect();
        Self {
            fields,
            members: uses,
        }
    }
}

fn field_declaration(declaration: &SyntaxNode) -> Option<&SyntaxNode> {
    declaration
        .children
        .iter()
        .filter(|c| c.kind == "memberDeclaration")
        .flat_map(|c| c.children.iter())
        .find(|c| c.kind == FIELD)
}

fn fields_of(declaration: &SyntaxNode) -> Vec<Field<'_>> {
    let Some(field) = field_declaration(declaration) else {
        return Vec::new();
    };
    let modifiers: Vec<String> = declaration
        .children
        .iter()
        .filter(|c| c.kind == "modifier")
        .map(text)
        .collect();
    descendants(field, "variableDeclarator")
        .into_iter()
        .map(|d| field_of(d, &modifiers))
        .collect()
}

fn field_of<'a>(declarator: &'a SyntaxNode, modifiers: &[String]) -> Field<'a> {
    let name = all_descendants(declarator)
        .into_iter()
        .find(|n| n.kind == "variableDeclaratorId")
        .map(text)
        .unwrap_or_default();
    let initializer = kid(declarator, "variableInitializer");
    Field {
        name,
        declarator,
        initializer: match initializer {
            None => Initializer::Missing,
            Some(i) if text(i) == NULL => Initializer::Null,
            Some(_) => Initializer::Value,
        },
        is_private: modifiers.iter().any(|m| m == "private"),
        is_static: modifiers.iter().any(|m| m == "static"),
        modifiers: modifiers.to_vec(),
        annotated: modifiers.iter().any(|m| m.starts_with('@')),
    }
}

fn member<'a>(declaration: &'a SyntaxNode, names: &BTreeSet<String>) -> MemberUse<'a> {
    let locals = if field_declaration(declaration).is_some() {
        BTreeSet::new()
    } else {
        local_names(declaration)
    };
    let mut accesses = Vec::new();
    walk(declaration, None, names, &locals, &mut accesses);
    let name = declaration
        .children
        .iter()
        .filter(|c| c.kind == "memberDeclaration")
        .flat_map(|c| c.children.iter())
        .find(|c| c.kind == members::METHOD)
        .and_then(|method| kid(method, "identifier"))
        .map(text)
        .unwrap_or_default();
    MemberUse {
        kind: kind_of(declaration),
        name,
        accesses,
    }
}

fn kind_of(declaration: &SyntaxNode) -> MemberKind {
    let constructor = declaration
        .children
        .iter()
        .filter(|c| c.kind == "memberDeclaration")
        .flat_map(|c| c.children.iter())
        .find(|c| c.kind == members::CONSTRUCTOR);
    match constructor {
        Some(c) if text(c).contains("{this(") => MemberKind::DelegatingConstructor,
        Some(_) => MemberKind::Constructor,
        None if declaration.children.iter().any(|c| c.kind == "block") => MemberKind::Initializer,
        None => MemberKind::Other,
    }
}

/// A node with a scope of its own: the names it declares hide fields only inside it.
fn is_scope(node: &SyntaxNode) -> bool {
    node.kind == "lambdaExpression" || node.kind == "classCreatorRest"
}

/// A node that opens a block scope: a block, a `catch` clause, a `for` or a `try` statement. The
/// names declared in it hide fields only inside it, not in the blocks next to it.
fn is_block_scope(node: &SyntaxNode) -> bool {
    node.kind == "block"
        || node.kind == "catchClause"
        || (node.kind == "statement"
            && node
            .children
            .first()
            .is_some_and(|c| c.kind == "'for'" || c.kind == "'try'"))
}

fn collect_names(node: &SyntaxNode, names: &mut BTreeSet<String>) {
    for child in &node.children {
        if child.kind == "variableDeclaratorId" {
            names.insert(text(child));
        } else if child.kind == "lambdaParameters" {
            names.extend(
                child
                    .children
                    .iter()
                    .filter(|c| c.kind == "identifier")
                    .map(text),
            );
            collect_names(child, names);
        } else if !is_scope(child) && !is_block_scope(child) {
            collect_names(child, names);
        }
    }
}

/// The names `node` declares itself, without those of the lambdas, anonymous classes and block
/// scopes in it.
fn local_names(node: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    collect_names(node, &mut names);
    names
}

/// The field that `written` names, as `x` or `this.x`.
fn named(written: &str, names: &BTreeSet<String>, locals: &BTreeSet<String>) -> Option<String> {
    // `Outer.this.x` names the field `x` of the enclosing instance, as `this.x` does.
    if let Some((qualifier, name)) = written.split_once(".this.")
        && !qualifier.contains('.')
    {
        return names.contains(name).then(|| name.to_owned());
    }
    if let Some(name) = written.strip_prefix(THIS) {
        return names.contains(name).then(|| name.to_owned());
    }
    (names.contains(written) && !locals.contains(written)).then(|| written.to_owned())
}

fn is_step(node: &SyntaxNode) -> bool {
    node.kind == EXPRESSION
        && node.children.len() == 2
        && node
            .children
            .iter()
            .any(|c| STEPS.contains(&c.kind.as_str()))
            && node.children.iter().any(|c| c.kind == EXPRESSION)
}

fn selects_member(node: &SyntaxNode, parent: Option<&SyntaxNode>) -> bool {
    parent.is_some_and(|p| {
        p.kind == EXPRESSION
            && p.children.len() >= 2
            && std::ptr::eq(&p.children[0], node)
            && text(&p.children[1]) == "."
    })
}

fn access<'a>(field: String, node: &'a SyntaxNode, usage: Use, dereferenced: bool) -> Access<'a> {
    Access {
        field,
        node,
        usage,
        dereferenced,
        deferred: false,
    }
}

fn walk<'a>(
    node: &'a SyntaxNode,
    parent: Option<&'a SyntaxNode>,
    names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut Vec<Access<'a>>,
) {
    if is_scope(node) {
        let inner: BTreeSet<String> = locals.union(&local_names(node)).cloned().collect();
        let mut later = Vec::new();
        for child in &node.children {
            walk(child, Some(node), names, &inner, &mut later);
        }
        out.extend(later.into_iter().map(|a| Access { deferred: true, ..a }));
    } else if is_block_scope(node) {
        let inner: BTreeSet<String> = locals.union(&local_names(node)).cloned().collect();
        for child in &node.children {
            walk(child, Some(node), names, &inner, out);
        }
    } else if is_assignment(node) {
        assignment(node, names, locals, out);
    } else if is_step(node) {
        step(node, names, locals, out);
    } else if let Some(field) = (node.kind == EXPRESSION)
        .then(|| named(&text(node), names, locals))
        .flatten()
    {
        out.push(access(field, node, Use::Read, selects_member(node, parent)));
    } else {
        for child in &node.children {
            walk(child, Some(node), names, locals, out);
        }
    }
}

fn write_use(value: &SyntaxNode) -> Use {
    if text(value) == NULL {
        Use::WriteNull
    } else {
        Use::Write
    }
}

fn assignment<'a>(
    node: &'a SyntaxNode,
    names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut Vec<Access<'a>>,
) {
    let target = &node.children[0];
    let value = &node.children[2];
    let Some(name) = named(&text(target), names, locals) else {
        walk(target, Some(node), names, locals, out);
        walk(value, Some(node), names, locals, out);
        other_instance(target, value, names, out);
        return;
    };
    if node.children[1].kind != "'='" {
        out.push(access(name.clone(), target, Use::Read, false));
    }
    walk(value, Some(node), names, locals, out);
    out.push(access(name, target, write_use(value), false));
}

/// Records `other.x = v` as a write of the field `x`, as a static factory does.
fn other_instance<'a>(
    target: &'a SyntaxNode,
    value: &SyntaxNode,
    names: &BTreeSet<String>,
    out: &mut Vec<Access<'a>>,
) {
    let written = text(target);
    let Some(dot) = written
        .rfind('.')
        .filter(|&at| at > 0 && written.find('.') == Some(at))
    else {
        return;
    };
    let field = &written[dot + 1..];
    if names.contains(field) {
        out.push(access(field.to_owned(), target, write_use(value), false));
    }
}

fn step<'a>(
    node: &'a SyntaxNode,
    names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut Vec<Access<'a>>,
) {
    let Some(operand) = node.children.iter().find(|c| c.kind == EXPRESSION) else {
        return;
    };
    match named(&text(operand), names, locals) {
        Some(name) => {
            out.push(access(name.clone(), operand, Use::Read, false));
            out.push(access(name, operand, Use::Write, false));
        }
        None => walk(operand, Some(node), names, locals, out),
    }
}

fn annotation_nodes(holder: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    for child in &holder.children {
        if child.kind == "annotation" {
            out.push(child);
        } else if HOLDERS.contains(&child.kind.as_str()) {
            out.extend(annotation_nodes(child));
        }
    }
    out
}

fn annotation_name(annotation: &SyntaxNode) -> String {
    let written = kid(annotation, "qualifiedName").map_or_else(|| text(annotation), text);
    written.rsplit('.').next().unwrap_or(&written).to_owned()
}

/// The simple names of the annotations of the class declaration of `visit`.
pub fn lombok_annotations(visit: &Visit<'_>) -> BTreeSet<String> {
    let up = &visit.ancestors;
    let Some(wrapper) = up.last() else {
        return BTreeSet::new();
    };
    let holder = if wrapper.kind == "memberDeclaration" && up.len() > 1 {
        up[up.len() - 2]
    } else {
        wrapper
    };
    let root = up.first().copied().unwrap_or(visit.node);
    annotation_nodes(holder)
        .into_iter()
        .filter(|note| !foreign_annotation(root, &text(note)))
        .map(annotation_name)
        .collect()
}

/// The annotations of a class whose fields a persistence provider reads and writes by reflection.
pub const PERSISTENCE_ANNOTATIONS: [&str; 3] = ["Entity", "Embeddable", "MappedSuperclass"];

/// The packages whose annotations of those names mark a stored class.
pub const PERSISTENCE_PACKAGES: [&str; 7] = [
    "javax.persistence",
    "jakarta.persistence",
    "androidx.room",
    "android.arch.persistence.room",
    "dev.morphia.annotations",
    "org.mongodb.morphia.annotations",
    "io.objectbox.annotation",
];

fn any_of(annotations: &BTreeSet<String>, names: &[&str]) -> bool {
    names.iter().any(|name| annotations.contains(*name))
}

/// Whether Lombok generates a constructor for a class with these annotations.
pub fn generates_constructor(annotations: &BTreeSet<String>) -> bool {
    any_of(annotations, &CONSTRUCTORS)
}

/// Whether Lombok may write the fields of a class with these annotations.
pub fn writes_fields(annotations: &BTreeSet<String>) -> bool {
    any_of(annotations, &WRITERS)
}

/// Whether Lombok may write or read the fields of a class with these annotations.
pub fn uses_fields(annotations: &BTreeSet<String>) -> bool {
    writes_fields(annotations) || any_of(annotations, &READERS)
}
