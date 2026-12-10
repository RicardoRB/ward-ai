//! The types a Kotlin declaration writes, as API references: the built-ins mapped to the JVM types
//! they compile to, resolved names, and the written text of what does not resolve.

use super::super::jtype::{JType, TypeParameter, TypeRefs, source};
use super::super::scope::{Imports, TypeScope};
use super::super::syntax::{child, children, find, text, token};
use std::collections::HashSet;
use ward_analysis_api::domain::api::{ApiTypeParameter, ApiTypeRef, ApiVisibility};
use ward_analysis_api::domain::ir::SyntaxNode;

const NULLABLE: &str = "?";
const TYPE: &str = "type";
const NAME: &str = "simpleIdentifier";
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
    ("String", "java.lang.String"),
    ("Any", "java.lang.Object"),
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
const BOXES: [(&str, &str); 8] = [
    ("boolean", "java.lang.Boolean"),
    ("byte", "java.lang.Byte"),
    ("short", "java.lang.Short"),
    ("char", "java.lang.Character"),
    ("int", "java.lang.Integer"),
    ("long", "java.lang.Long"),
    ("float", "java.lang.Float"),
    ("double", "java.lang.Double"),
];

/// The leaf texts under `node`, comments left out.
fn tokens(node: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    collect(node, &mut found);
    found
}

fn collect(node: &SyntaxNode, found: &mut Vec<String>) {
    if node.kind == "comment" {
        return;
    }
    if node.children.is_empty() {
        found.push(token(node).to_owned());
        return;
    }
    node.children.iter().for_each(|child| collect(child, found));
}

fn segments(identifier: &SyntaxNode) -> Vec<String> {
    tokens(identifier).into_iter().filter(|token| token != ".").collect()
}

/// The package and imports of a Kotlin file.
pub(super) fn imports(root: &SyntaxNode) -> Imports {
    let mut imports = Imports {
        package: find(root, "packageHeader")
            .and_then(|header| child(header, "identifier"))
            .map(|name| segments(name).join("."))
            .unwrap_or_default(),
        ..Imports::default()
    };
    for list in root.children.iter().filter_map(|child| find(child, "importList")) {
        for header in children(list, "importHeader") {
            let Some(name) = child(header, "identifier") else {
                continue;
            };
            let dotted = segments(name).join(".");
            if text(header).ends_with('*') {
                imports.on_demand.push(dotted);
            } else {
                let simple = dotted.rsplit('.').next().unwrap_or("").to_owned();
                imports.single.insert(simple, dotted);
            }
        }
    }
    imports
}

/// The type the `type` node writes, when it names a built-in or a class that resolves.
fn kotlin_type(node: &SyntaxNode, scope: &TypeScope<'_>) -> Option<JType> {
    let user = user_type(node)?;
    let nullable = text(node).ends_with(NULLABLE);
    let mut names = Vec::new();
    let mut arguments = Vec::new();
    for simple in children(user, "simpleUserType") {
        names.push(text(child(simple, NAME).unwrap_or(simple)));
        arguments = child(simple, "typeArguments")
            .map(|found| type_arguments(found, scope))
            .unwrap_or_default();
    }
    named(&names, arguments, nullable, scope)
}

/// The user type a written type names; a function type names none, only its parts do.
fn user_type(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "functionType" => None,
        "userType" => Some(node),
        _ => node.children.iter().find_map(user_type),
    }
}

fn type_arguments(node: &SyntaxNode, scope: &TypeScope<'_>) -> Vec<JType> {
    let found: Option<Vec<JType>> = children(node, "typeProjection")
        .into_iter()
        .map(|projection| {
            child(projection, TYPE)
                .and_then(|written| kotlin_type(written, scope))
                .map(boxed)
        })
        .collect();
    found.unwrap_or_default()
}

fn boxed(type_: JType) -> JType {
    match &type_ {
        JType::Primitive(name) => lookup(&BOXES, name).map_or(type_.clone(), JType::class),
        _ => type_,
    }
}

fn lookup(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(key, _)| *key == name)
        .map(|(_, value)| *value)
}

fn named(
    names: &[String],
    arguments: Vec<JType>,
    nullable: bool,
    scope: &TypeScope<'_>,
) -> Option<JType> {
    let first = names.first()?;
    if names.len() == 1
        && let Some(builtin) = builtin(first, &arguments, nullable, scope)
    {
        return Some(builtin);
    }
    scope
        .resolve(names)
        .map(|name| JType::Class { name, arguments })
}

fn builtin(
    name: &str,
    arguments: &[JType],
    nullable: bool,
    scope: &TypeScope<'_>,
) -> Option<JType> {
    if scope.is_variable(name) {
        return Some(JType::Variable(name.to_owned()));
    }
    if scope.imports().single.contains_key(name) {
        return None;
    }
    if let Some(primitive) = lookup(&PRIMITIVES, name) {
        let found = JType::Primitive(primitive.to_owned());
        return Some(if nullable { boxed(found) } else { found });
    }
    if let ("Array", [only]) = (name, arguments) {
        return Some(JType::Array(Box::new(only.clone())));
    }
    lookup(&CLASSES, name).map(|binary| JType::Class {
        name: binary.to_owned(),
        arguments: arguments.to_vec(),
    })
}

/// The scope and type-variable keys of a place in a Kotlin file.
#[derive(Clone)]
pub(super) struct Refs<'a> {
    pub scope: TypeScope<'a>,
    pub refs: TypeRefs,
}

impl<'a> Refs<'a> {
    pub(super) fn with_scope(&self, scope: TypeScope<'a>) -> Self {
        Self {
            scope,
            refs: self.refs.clone(),
        }
    }

    /// The type `written` writes, with its nullability; one that does not resolve keeps its text.
    pub(super) fn of(&self, written: &SyntaxNode) -> ApiTypeRef {
        let base = self
            .resolve(written)
            .map_or_else(|| written_type(written, &self.scope), |found| self.refs.of(&found));
        if text(written).ends_with(NULLABLE) {
            ApiTypeRef {
                text: format!("{}{NULLABLE}", base.text),
                nullable: true,
                ..base
            }
        } else {
            base
        }
    }

    fn resolve(&self, written: &SyntaxNode) -> Option<JType> {
        if find(written, "functionType").is_some() {
            return None;
        }
        let generic = find(written, "typeArguments").is_some();
        kotlin_type(written, &self.scope).filter(|found| {
            !generic || !matches!(found, JType::Class { arguments, .. } if arguments.is_empty())
        })
    }
}

/// A type that does not resolve, such as a function type, by its text with the head name
/// qualified when it resolves.
fn written_type(written: &SyntaxNode, scope: &TypeScope<'_>) -> ApiTypeRef {
    let whole = text(written);
    let all = whole.trim_end_matches('?');
    let cut = all
        .char_indices()
        .find(|(_, c)| !(c.is_alphanumeric() || ".`_".contains(*c)))
        .map_or(all.len(), |(index, _)| index);
    let head = &all[..cut];
    let parts: Vec<String> = head.split('.').map(str::to_owned).collect();
    let qualified = scope
        .resolve(&parts)
        .map_or_else(|| head.to_owned(), |binary| source(&binary));
    let full = format!("{qualified}{}", &all[cut..]);
    ApiTypeRef {
        text: full.clone(),
        key: full,
        erasure: qualified,
        nullable: false,
    }
}

/// The type of a declaration that writes none.
pub(super) fn inferred() -> ApiTypeRef {
    ApiTypeRef::of(ApiTypeRef::INFERRED)
}

/// `void`, the type of `Unit`.
pub(super) fn unit() -> ApiTypeRef {
    ApiTypeRef::of("void")
}

/// The class `binary` itself.
pub(super) fn named_class(binary: &str) -> ApiTypeRef {
    ApiTypeRef::of(&source(binary))
}

/// The array of `element`, the type of a `vararg` parameter.
pub(super) fn array(element: &ApiTypeRef) -> ApiTypeRef {
    ApiTypeRef {
        text: format!("{}[]", element.text),
        key: format!("{}[]", element.key),
        erasure: format!("{}[]", element.erasure),
        nullable: false,
    }
}

/// The modifier words written before a declaration; annotations are not modifiers.
pub(super) struct Modifiers(HashSet<String>);

impl Modifiers {
    pub(super) fn of(declaration: &SyntaxNode) -> Self {
        let words = declaration
            .children
            .iter()
            .filter(|child| child.kind == "modifierList" || child.kind == "functionModifierList")
            .flat_map(|list| children(list, "modifier"))
            .flat_map(tokens)
            .map(|word| word.trim().to_owned())
            .filter(|word| !word.is_empty())
            .collect();
        Self(words)
    }

    pub(super) fn has(&self, word: &str) -> bool {
        self.0.contains(word)
    }

    /// Public unless written otherwise; `internal` is module-only.
    pub(super) fn visibility(&self) -> ApiVisibility {
        if self.has("private") {
            ApiVisibility::Private
        } else if self.has("internal") {
            ApiVisibility::Package
        } else if self.has("protected") {
            ApiVisibility::Protected
        } else {
            ApiVisibility::Public
        }
    }

    /// The written visibility, or `fallback` when the declaration writes none.
    pub(super) fn visibility_or(&self, fallback: ApiVisibility) -> ApiVisibility {
        let written = ["private", "internal", "protected", "public"]
            .iter()
            .any(|word| self.has(word));
        if written { self.visibility() } else { fallback }
    }
}

/// The names of the type parameters `owner` declares.
pub(super) fn type_parameter_names(owner: &SyntaxNode) -> Vec<String> {
    parameter_nodes(owner).into_iter().map(parameter_name).collect()
}

/// The references inside `owner`, whose scope already has its type variables, and its type
/// parameters; `key` separates class from method variables.
pub(super) fn declare<'a>(
    owner: &SyntaxNode,
    key: &str,
    outer: &Refs<'a>,
) -> (Refs<'a>, Vec<ApiTypeParameter>) {
    let nodes = parameter_nodes(owner);
    let resolved: Vec<TypeParameter> = nodes
        .iter()
        .map(|node| TypeParameter {
            name: parameter_name(node),
            bounds: bounds(node, owner)
                .into_iter()
                .filter_map(|bound| kotlin_type(bound, &outer.scope))
                .collect(),
        })
        .collect();
    let inner = Refs {
        scope: outer.scope.clone(),
        refs: outer.refs.with(key, &resolved),
    };
    let found = nodes
        .iter()
        .map(|node| ApiTypeParameter {
            name: parameter_name(node),
            bounds: bounds(node, owner).into_iter().map(|b| inner.of(b)).collect(),
            variance: variance(node).to_owned(),
        })
        .collect();
    (inner, found)
}

fn parameter_nodes(owner: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(owner, "typeParameters").map_or_else(Vec::new, |list| children(list, "typeParameter"))
}

fn parameter_name(parameter: &SyntaxNode) -> String {
    child(parameter, NAME).map_or_else(|| "*".to_owned(), text)
}

/// The bound written after the colon and the bounds of a `where` clause.
fn bounds<'n>(parameter: &'n SyntaxNode, owner: &'n SyntaxNode) -> Vec<&'n SyntaxNode> {
    let name = parameter_name(parameter);
    let mut found = children(parameter, TYPE);
    let constraints = child(owner, "typeConstraints")
        .map_or_else(Vec::new, |clause| children(clause, "typeConstraint"));
    for constraint in constraints {
        if child(constraint, NAME).is_some_and(|written| text(written) == name) {
            found.extend(children(constraint, TYPE));
        }
    }
    found
}

fn variance(parameter: &SyntaxNode) -> &'static str {
    let modifiers = Modifiers::of(parameter);
    if modifiers.has("in") {
        "in"
    } else if modifiers.has("out") {
        "out"
    } else {
        ""
    }
}
