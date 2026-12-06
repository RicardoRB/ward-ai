//! Reads the imports of a Kotlin file and the types it writes, mapping the Kotlin built-ins to the
//! JVM types they compile to, as 0.12.x `KotlinTypes` does.
use crate::domain::types::jtype::{JType, OBJECT, STRING};
use crate::domain::types::scope::{Exists, Imports, TypeScope};
use crate::domain::types::syntax::{child, children, find, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

const PRIMITIVES: [(&str, &str); 9] = [
    ("Int", "int"),
    ("Long", "long"),
    ("Short", "short"),
    ("Byte", "byte"),
    ("Float", "float"),
    ("Double", "double"),
    ("Boolean", "boolean"),
    ("Char", "char"),
    ("Unit", "void"),
];

const CLASSES: [(&str, &str); 19] = [
    ("String", STRING),
    ("Any", OBJECT),
    ("Number", "java.lang.Number"),
    ("CharSequence", "java.lang.CharSequence"),
    ("Comparable", "java.lang.Comparable"),
    ("Throwable", "java.lang.Throwable"),
    ("Iterable", "java.lang.Iterable"),
    ("MutableIterable", "java.lang.Iterable"),
    ("Iterator", "java.util.Iterator"),
    ("Collection", "java.util.Collection"),
    ("MutableCollection", "java.util.Collection"),
    ("List", "java.util.List"),
    ("MutableList", "java.util.List"),
    ("Set", "java.util.Set"),
    ("MutableSet", "java.util.Set"),
    ("Map", "java.util.Map"),
    ("MutableMap", "java.util.Map"),
    ("Exception", "java.lang.Exception"),
    ("RuntimeException", "java.lang.RuntimeException"),
];

/// The leaf tokens under `node`, comments left out.
pub(super) fn tokens(node: &SyntaxNode) -> Vec<String> {
    if node.kind == "comment" {
        return Vec::new();
    }
    if node.children.is_empty() {
        return vec![crate::domain::types::syntax::token(node).to_owned()];
    }
    node.children.iter().flat_map(tokens).collect()
}

/// The dotted names of an `identifier` node.
fn segments(identifier: &SyntaxNode) -> Vec<String> {
    tokens(identifier).into_iter().filter(|token| token != ".").collect()
}

/// The imports and package of a Kotlin file; an alias is not read, as in 0.12.x.
pub(super) fn imports(root: &SyntaxNode) -> Imports {
    let mut single = HashMap::new();
    let mut on_demand = Vec::new();
    for list in root.children.iter().filter_map(|part| find(part, "importList")) {
        for header in children(list, "importHeader") {
            let Some(name) = child(header, "identifier") else { continue };
            let dotted = segments(name).join(".");
            if text(header).ends_with('*') {
                on_demand.push(dotted);
            } else {
                let simple = dotted.rsplit('.').next().unwrap_or(&dotted).to_owned();
                single.insert(simple, dotted);
            }
        }
    }
    let package = find(root, "packageHeader").and_then(|header| child(header, "identifier")).map(|name| segments(name).join(".")).unwrap_or_default();
    Imports::kotlin(package, single, on_demand)
}

/// The type a `type` node writes.
pub(super) fn written(node: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>) -> Option<JType> {
    let user = user_type(node)?;
    let nullable = text(node).ends_with('?');
    let mut names = Vec::new();
    let mut arguments = Vec::new();
    for simple in children(user, "simpleUserType") {
        names.push(text(child(simple, "simpleIdentifier").unwrap_or(simple)));
        arguments = child(simple, "typeArguments").map(|found| type_arguments(found, scope, exists)).unwrap_or_default();
    }
    named(&names, arguments, nullable, scope, exists)
}

/// The user type a written type names; a function type names none, only its parts do.
fn user_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "functionType" => None,
        "userType" => Some(node),
        _ => node.children.iter().find_map(user_type),
    }
}

fn type_arguments(node: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>) -> Vec<JType> {
    let mut found = Vec::new();
    for projection in children(node, "typeProjection") {
        let Some(argument) = child(projection, "type").and_then(|ty| written(ty, scope, exists)) else { return Vec::new() };
        found.push(argument.boxed());
    }
    found
}

/// The type the written `names` name, with `arguments`.
pub(super) fn named(names: &[String], arguments: Vec<JType>, nullable: bool, scope: &TypeScope, exists: Exists<'_>) -> Option<JType> {
    let first = names.first()?;
    if names.len() == 1
        && let Some(builtin) = builtin(first, &arguments, nullable, scope)
    {
        return Some(builtin);
    }
    let segments: Vec<&str> = names.iter().map(String::as_str).collect();
    scope.resolve(exists, &segments).map(|name| JType::Class { name, args: arguments })
}

/// The built-in a simple name stands for; none when an import of that name shadows it.
fn builtin(name: &str, arguments: &[JType], nullable: bool, scope: &TypeScope) -> Option<JType> {
    if scope.is_variable(name) {
        return Some(JType::Var(name.to_owned()));
    }
    if scope.single_import(name).is_some() {
        return None;
    }
    if let Some((_, primitive)) = PRIMITIVES.iter().find(|(kotlin, _)| *kotlin == name) {
        let primitive = JType::primitive(primitive);
        return Some(if nullable { primitive.boxed() } else { primitive });
    }
    if name == "Array" && arguments.len() == 1 {
        return Some(JType::Array(Box::new(arguments[0].clone())));
    }
    CLASSES.iter().find(|(kotlin, _)| *kotlin == name).map(|(_, binary)| JType::Class { name: (*binary).to_owned(), args: arguments.to_vec() })
}
