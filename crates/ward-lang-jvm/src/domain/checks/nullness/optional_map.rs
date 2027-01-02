//! A `map` of an `Optional`, or a `transform` of a Guava one, whose function returns an Optional of
//! the same library. The method and the two Optionals come from the call facts, else from what the
//! file declares; a method of the same name on any other type is left alone.
use crate::domain::checks::imports::import_declarations::{self, Import};
use crate::domain::checks::jnodes::{kids, name, type_text};
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// The library an `Optional` comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Library {
    Jdk,
    Guava,
}

impl Library {
    const ALL: [Self; 2] = [Self::Jdk, Self::Guava];

    const fn class(self) -> &'static str {
        match self {
            Self::Jdk => "java.util.Optional",
            Self::Guava => "com.google.common.base.Optional",
        }
    }

    /// The method that applies a function to the value.
    const fn mapping(self) -> &'static str {
        match self {
            Self::Jdk => "map",
            Self::Guava => "transform",
        }
    }

    fn of_class(class: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|library| library.class() == class)
    }
}

/// The methods that make an Optional, in either library.
const FACTORIES: [&str; 5] = ["of", "ofNullable", "empty", "fromNullable", "absent"];

/// The bodies of types, whose own variables are fields.
const BODIES: [&str; 4] = [
    "classBody",
    "recordBody",
    "enumBodyDeclarations",
    "interfaceBody",
];

/// The other nodes past which a declaration belongs to a narrower scope.
const INNER_SCOPES: [&str; 2] = ["block", "lambdaExpression"];

/// The declarations that name a variable with `variableDeclaratorId`.
const DECLARATIONS: [&str; 6] = [
    "localVariableDeclaration",
    "fieldDeclaration",
    "formalParameter",
    "lastFormalParameter",
    "enhancedForControl",
    "resource",
];

/// What a part of the tree says about the declaration of a variable.
#[derive(Debug, PartialEq, Eq)]
enum Declaration {
    /// It does not declare the name.
    Absent,
    /// It declares the name without a type a rule reads.
    Untyped,
    /// It declares the name with this written type.
    Typed(String),
}

/// What `mapped-to-optional` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

/// A mapping call whose function builds an Optional of the library of the value mapped.
pub fn mapped_to_optional() -> TypedFind {
    Box::new(|root, types| {
        let file = import_declarations::declarations(root);
        let shadowed = declares_type(root, "Optional");
        let names = Names {
            imports: &file,
            shadowed,
        };
        visits(root, &|k| k == "expression")
            .iter()
            .filter(|visit| flattens(&names, types, visit))
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// What the file says about the name `Optional`.
struct Names<'a> {
    imports: &'a [Import],
    /// Whether the file declares a type of that name.
    shadowed: bool,
}

fn declares_type(root: &SyntaxNode, wanted: &str) -> bool {
    const KINDS: [&str; 5] = [
        "classDeclaration",
        "interfaceDeclaration",
        "enumDeclaration",
        "recordDeclaration",
        "typeParameter",
    ];
    all_descendants(root)
        .into_iter()
        .any(|node| KINDS.contains(&node.kind.as_str()) && name(node) == wanted)
}

impl Names<'_> {
    /// The library the written class name stands for.
    fn library(&self, written: &str) -> Option<Library> {
        if written != "Optional" {
            return Library::of_class(written);
        }
        let single = self.imports.iter().find(|import| {
            !import.is_static && !import.star && import.name.ends_with(".Optional")
        })?;
        Library::of_class(&single.name).filter(|_| !self.shadowed)
    }
}

/// A call written `receiver.method(arguments)`.
struct Call<'a> {
    receiver: &'a SyntaxNode,
    method: String,
    arguments: Vec<&'a SyntaxNode>,
}

fn call_of(expression: &SyntaxNode) -> Option<Call<'_>> {
    let [receiver, dot, call] = expression.children.as_slice() else {
        return None;
    };
    if dot.kind != "'.'" || call.kind != "methodCall" {
        return None;
    }
    let arguments = call.child("arguments")
        .and_then(|a| a.child("expressionList"))
        .map_or_else(Vec::new, |list| kids(list, "expression"));
    Some(Call {
        receiver,
        method: name(call),
        arguments,
    })
}

/// The expression that is the whole body of the lambda `argument` is.
fn lambda_result(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    let lambda = argument.child("lambdaExpression")?;
    lambda.child("lambdaBody")?.child("expression")
}

/// The library of `Optional.of(..)` and its siblings; the facts of the call decide which class it
/// is, else the imports.
fn built(names: &Names<'_>, types: &UnitTypeFacts, expression: &SyntaxNode) -> Option<Library> {
    let call = call_of(expression)?;
    let written = type_text(call.receiver);
    let optional = written == "Optional" || Library::of_class(&written).is_some();
    if !optional || !FACTORIES.contains(&call.method.as_str()) {
        return None;
    }
    match declaring_class(types, expression) {
        Some(class) => Library::of_class(class),
        None => names.library(&written),
    }
}

fn declaring_class<'t>(types: &'t UnitTypeFacts, expression: &SyntaxNode) -> Option<&'t str> {
    let target = types.call_target(&expression.span)?;
    Some(target.declaring_type.as_ref()?.name.as_str())
}

fn flattens(names: &Names<'_>, types: &UnitTypeFacts, visit: &Visit<'_>) -> bool {
    let Some(call) = call_of(visit.node) else {
        return false;
    };
    let [argument] = call.arguments.as_slice() else {
        return false;
    };
    let mapping = Library::ALL
        .into_iter()
        .any(|library| library.mapping() == call.method);
    let Some(result) = lambda_result(argument).filter(|_| mapping) else {
        return false;
    };
    let Some(inner) = built(names, types, result) else {
        return false;
    };
    let outer = match declaring_class(types, visit.node) {
        Some(class) => Library::of_class(class),
        None => written_library(names, types, call.receiver, &visit.ancestors),
    };
    outer == Some(inner) && inner.mapping() == call.method
}

/// The library of a receiver that the file itself shows to be an Optional: a factory call, or a
/// variable declared as one.
fn written_library(
    names: &Names<'_>,
    types: &UnitTypeFacts,
    receiver: &SyntaxNode,
    ancestors: &[&SyntaxNode],
) -> Option<Library> {
    if let Some(library) = built(names, types, receiver) {
        return Some(library);
    }
    let (variable, fields_only) = variable_of(receiver)?;
    let written = declared_type(&variable, receiver, ancestors, fields_only)?;
    names.library(written.split('<').next().unwrap_or_default())
}

/// The name of a `name` or `this.name` receiver, and whether only a field can be meant.
fn variable_of(receiver: &SyntaxNode) -> Option<(String, bool)> {
    if let [primary] = receiver.children.as_slice() {
        let identifier = primary.child("identifier").filter(|_| primary.kind == "primary")?;
        return Some((text(identifier), false));
    }
    let [this, dot, field] = receiver.children.as_slice() else {
        return None;
    };
    let through_this = dot.kind == "'.'" && field.kind == "identifier" && text(this) == "this";
    through_this.then(|| (text(field), true))
}

/// The written type of the variable `wanted` as the nearest scope around `receiver` declares it;
/// none when it is declared without a readable type, or may be inherited.
fn declared_type(
    wanted: &str,
    receiver: &SyntaxNode,
    ancestors: &[&SyntaxNode],
    fields_only: bool,
) -> Option<String> {
    let before = receiver.span.start_offset();
    for (index, node) in ancestors.iter().enumerate().rev() {
        let body = BODIES.contains(&node.kind.as_str());
        if fields_only && !body {
            continue;
        }
        let declared = if body {
            field_of(node, wanted)
        } else {
            declared_in(node, wanted, before)
        };
        match declared {
            Declaration::Typed(written) => return Some(written),
            Declaration::Untyped => return None,
            Declaration::Absent => {}
        }
        if body && (fields_only || inherits_fields(&ancestors[..index])) {
            return None;
        }
    }
    None
}

/// The field of `body` named `wanted`; the parameters and locals of its members are not fields.
fn field_of(body: &SyntaxNode, wanted: &str) -> Declaration {
    let fields = body
        .children
        .iter()
        .filter_map(|holder| {
            holder.child("memberDeclaration").or_else(|| holder.child("interfaceMemberDeclaration"))
        })
        .flat_map(|member| member.children.iter())
        .filter(|d| d.kind == "fieldDeclaration" || d.kind == "constDeclaration");
    first_declaration(fields, wanted)
}

/// Whether the class whose body follows these ancestors may inherit a field.
fn inherits_fields(around: &[&SyntaxNode]) -> bool {
    around.last().is_none_or(|owner| {
        owner.kind == "classCreatorRest"
            || owner.children.iter().any(|c| c.kind == "'extends'" || c.kind == "'implements'")
    })
}

/// The declaration of `wanted` that `scope` itself makes before the offset `before`.
fn declared_in(scope: &SyntaxNode, wanted: &str, before: usize) -> Declaration {
    let earlier = scope
        .children
        .iter()
        .filter(|child| child.span.start_offset() < before);
    first_declaration(earlier, wanted)
}

/// The first declaration of `wanted` under one of `nodes`.
fn first_declaration<'a>(
    nodes: impl Iterator<Item = &'a SyntaxNode>,
    wanted: &str,
) -> Declaration {
    nodes
        .map(|node| declaration_under(node, wanted))
        .find(|declared| *declared != Declaration::Absent)
        .unwrap_or(Declaration::Absent)
}

fn declaration_under(node: &SyntaxNode, wanted: &str) -> Declaration {
    let kind = node.kind.as_str();
    if INNER_SCOPES.contains(&kind) || BODIES.contains(&kind) {
        return Declaration::Absent;
    }
    if names_variable(node, wanted) {
        return node.child("typeType")
            .map(type_text)
            .filter(|written| !written.ends_with(']') && !declares_array(node, wanted))
            .map_or(Declaration::Untyped, Declaration::Typed);
    }
    if binds_without_type(node, wanted) {
        return Declaration::Untyped;
    }
    first_declaration(node.children.iter(), wanted)
}

/// Whether the node is a declaration that names `wanted`.
fn names_variable(node: &SyntaxNode, wanted: &str) -> bool {
    DECLARATIONS.contains(&node.kind.as_str()) && declarator(node, wanted).is_some()
}

/// The `variableDeclaratorId` of `wanted` under a declaration.
fn declarator<'a>(declaration: &'a SyntaxNode, wanted: &str) -> Option<&'a SyntaxNode> {
    all_descendants(declaration).into_iter().find(|id| {
        id.kind == "variableDeclaratorId" && name(id) == wanted
    })
}

fn declares_array(declaration: &SyntaxNode, wanted: &str) -> bool {
    declarator(declaration, wanted).is_some_and(|id| id.children.iter().any(|c| c.kind == "'['"))
}

/// Whether the node binds `wanted` without a type a rule reads: a `var`, a lambda or catch
/// parameter, a type pattern, a record component or a constant of an interface.
fn binds_without_type(node: &SyntaxNode, wanted: &str) -> bool {
    match node.kind.as_str() {
        "localVariableDeclaration" | "catchClause" | "lambdaParameters" | "constantDeclarator"
        | "recordComponent" => {
            kids(node, "identifier").iter().any(|id| text(id) == wanted)
        }
        "typeType" => node.child("classOrInterfaceType")
            .and_then(|t| t.child("classType"))
            .is_some_and(|t| kids(t, "typeIdentifier").iter().skip(1).any(|id| text(id) == wanted)),
        _ => false,
    }
}
