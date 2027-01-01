//! The classes a Kotlin file declares, as 0.12.x `KotlinUnitModel` and `KotlinClassReader` read
//! them: their primary-constructor properties, properties and member functions with declared
//! types. A member without a declared type is left out, so it is unknown.
use super::names::{imports, written};
use crate::domain::types::jtype::JType;
use crate::domain::types::model::{ABSTRACT, Arity, CONSTRUCTOR, JvmClass, JvmField, JvmMethod, Kind, PRIVATE, PUBLIC, SUSPEND, TypeParam, Unresolved};
use crate::domain::types::scope::{Exists, TypeScope, qualified};
use crate::domain::types::syntax::{child, children, find, has_token, text};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

const SIMPLE: &str = "simpleIdentifier";
const RESTRICTED_API: &str = "com.google.errorprone.annotations.RestrictedApi";
const MEMBER_KINDS: [&str; 4] = ["functionDeclaration", "propertyDeclaration", "classDeclaration", "objectDeclaration"];

/// A class with the syntax it came from.
pub(super) struct Declared<'a> {
    pub class: JvmClass,
    pub node: &'a SyntaxNode,
    pub scope: TypeScope,
    pub members: Vec<&'a SyntaxNode>,
}

/// A Kotlin unit read as classes.
pub(super) struct UnitModel<'a> {
    pub scope: TypeScope,
    pub classes: Vec<Declared<'a>>,
}

impl UnitModel<'_> {
    /// The classes the unit declares, by binary name.
    pub(super) fn declared(&self) -> HashMap<String, JvmClass> {
        self.classes.iter().map(|declared| (declared.class.name.clone(), declared.class.clone())).collect()
    }
}

/// The binary names of the top-level classes of a unit.
pub(super) fn declared_names(tree: &SyntaxNode) -> Vec<String> {
    let package = imports(tree).package;
    top_classes(tree).into_iter().map(|node| qualified(&package, &name_of(node))).collect()
}

/// Reads the unit `tree`; `exists` tells what classes the rest of the world has.
pub(super) fn read_unit<'a>(tree: &'a SyntaxNode, exists: Exists<'_>) -> UnitModel<'a> {
    let imports = imports(tree);
    let package = imports.package.clone();
    let scope = TypeScope::new(imports);
    let classes = top_classes(tree).into_iter().map(|node| read_class(node, &qualified(&package, &name_of(node)), &scope, exists)).collect();
    UnitModel { scope, classes }
}

fn top_classes(tree: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    collect_classes(tree, &mut found);
    found
}

fn collect_classes<'a>(node: &'a SyntaxNode, out: &mut Vec<&'a SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "classDeclaration" => out.push(part),
            "kotlinFile" | "topLevelObject" => collect_classes(part, out),
            _ => {}
        }
    }
}

fn name_of(declaration: &SyntaxNode) -> String {
    child(declaration, SIMPLE).map(text).unwrap_or_default()
}

/// The member declarations of a class, wherever the grammar put the class body.
fn members(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    declaration.children.iter().for_each(|part| collect_members(part, &mut found));
    found
}

fn collect_members<'a>(node: &'a SyntaxNode, found: &mut Vec<&'a SyntaxNode>) {
    if MEMBER_KINDS.contains(&node.kind.as_str()) {
        found.push(node);
        return;
    }
    node.children.iter().for_each(|part| collect_members(part, found));
}

fn read_class<'a>(node: &'a SyntaxNode, binary: &str, scope: &TypeScope, exists: Exists<'_>) -> Declared<'a> {
    let params = type_params(node);
    let inner = scope.in_class(binary, &params);
    let interface = has_token(node, "interface");
    let mut fields = Vec::new();
    let mut methods = Vec::new();
    let mut unresolved = Vec::new();
    unresolved.extend(constructor(node, &inner, exists, interface, &mut fields, &mut methods));
    unresolved.extend(constructor_parameters(node).into_iter().filter_map(unread_callable_parameter));
    let members = members(node);
    for member in &members {
        match member.kind.as_str() {
            "propertyDeclaration" => unresolved.extend(property_member(member, &inner, exists, &mut fields, &mut methods)),
            "functionDeclaration" => match function(member, &inner, exists) {
                Some(Ok(found)) => methods.push(found),
                Some(Err(left_out)) => unresolved.push(left_out),
                None => {}
            },
            _ => {}
        }
    }
    let (superclass, interfaces, unread) = supertypes(node, &inner, exists);
    let flags = if text(node).starts_with("abstract") { ABSTRACT } else { 0 };
    let class = JvmClass {
        name: binary.to_owned(),
        kind: if interface { Kind::Interface } else { Kind::Class },
        access: PUBLIC | flags,
        superclass: if interface { None } else { superclass },
        interfaces,
        type_params: params,
        fields,
        methods,
        unresolved,
        annotations: annotations(node, scope, exists),
        annotation_values: Default::default(),
        member_classes: Vec::new(),
        sealed: false,
        unresolved_supertype: unread || is_expected(node),
    };
    Declared { class, node, scope: inner, members }
}

/// Reads the primary constructor and its properties; gives the constructor back when a parameter
/// type does not resolve.
fn constructor(node: &SyntaxNode, inner: &TypeScope, exists: Exists<'_>, interface: bool, fields: &mut Vec<JvmField>, methods: &mut Vec<JvmMethod>) -> Option<Unresolved> {
    let mut types = Vec::new();
    let mut resolved = true;
    for parameter in constructor_parameters(node) {
        let ty = child(parameter, "type").and_then(|ty| written(ty, inner, exists));
        resolved &= ty.is_some();
        let Some(ty) = ty else { continue };
        types.push(ty.clone());
        if has_token(parameter, "val") || has_token(parameter, "var") {
            property(&text(child(parameter, SIMPLE).unwrap_or(parameter)), ty, has_token(parameter, "var"), fields, methods);
        }
    }
    if interface {
        return None;
    }
    if resolved {
        methods.push(method(CONSTRUCTOR, types, JType::primitive("void")));
        return None;
    }
    Some(Unresolved { name: CONSTRUCTOR.to_owned(), arity: arity(&constructor_parameters(node)) })
}

/// The numbers of arguments that parameters take: one with a default may be left out, and a
/// `vararg` takes any number.
fn arity(parameters: &[&SyntaxNode]) -> Arity {
    let varargs = parameters.iter().any(|parameter| is_vararg(parameter));
    let least = parameters.iter().filter(|parameter| !has_token(parameter, "=") && !is_vararg(parameter)).count();
    Arity { least, most: (!varargs).then_some(parameters.len()) }
}

fn is_vararg(parameter: &SyntaxNode) -> bool {
    children(parameter, "modifierList")
        .iter()
        .any(|list| text(list).split_whitespace().any(|word| word == "vararg"))
}

fn constructor_parameters(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(node, "primaryConstructor").and_then(|ctor| child(ctor, "classParameters")).map(|list| children(list, "classParameter")).unwrap_or_default()
}

/// Whether the class is an `expect` declaration: the `actual` one of a platform may hold members
/// that it does not list, so it says no more about them than one with a supertype that is not read.
fn is_expected(node: &SyntaxNode) -> bool {
    children(node, "modifierList").iter().any(|list| text(list).split_whitespace().any(|word| word == "expect"))
}

/// The superclass and interfaces the class writes, and whether one of the types it writes, also
/// before `by`, does not resolve. The implicit `Any` is not written.
fn supertypes(node: &SyntaxNode, inner: &TypeScope, exists: Exists<'_>) -> (Option<JType>, Vec<JType>, bool) {
    let mut superclass = Some(JType::object());
    let mut interfaces = Vec::new();
    let mut unread = false;
    let specifiers = child(node, "delegationSpecifiers").map(|found| children(found, "delegationSpecifier")).unwrap_or_default();
    for specifier in specifiers {
        let invocation = child(specifier, "constructorInvocation");
        let holder = invocation.or_else(|| child(specifier, "explicitDelegation")).unwrap_or(specifier);
        let ty = child(holder, "userType").and_then(|user| written(user, inner, exists)).filter(|ty| matches!(ty, JType::Class { .. }));
        match ty {
            Some(ty) if invocation.is_some() => superclass = Some(ty),
            Some(ty) => interfaces.push(ty),
            None => unread = true,
        }
    }
    (superclass, interfaces, unread)
}

fn type_params(node: &SyntaxNode) -> Vec<TypeParam> {
    child(node, "typeParameters")
        .map(|list| children(list, "typeParameter"))
        .unwrap_or_default()
        .into_iter()
        .map(|parameter| TypeParam { name: text(child(parameter, SIMPLE).unwrap_or(parameter)), bounds: Vec::new() })
        .collect()
}

fn method(name: &str, params: Vec<JType>, returns: JType) -> JvmMethod {
    JvmMethod {
        equals: None,
        name: name.to_owned(),
        access: PUBLIC,
        type_params: Vec::new(),
        params,
        returns,
        thrown: Vec::new(),
        annotations: Vec::new(),
        param_annotations: Vec::new(),
        compatible_with: Vec::new(),
        annotation_values: Default::default(),
        param_names: Vec::new(),
        holds: None,
    }
}

/// A property: its private field, its getter and, when it is a `var`, its setter.
fn property(name: &str, ty: JType, mutable: bool, fields: &mut Vec<JvmField>, methods: &mut Vec<JvmMethod>) {
    fields.push(JvmField { name: name.to_owned(), access: PRIVATE, ty: ty.clone(), constant: None, annotations: Vec::new() });
    let mut letters = name.chars();
    let suffix: String = letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default();
    let getter = if ty.is_primitive_named("boolean") { "is" } else { "get" };
    methods.push(method(&format!("{getter}{suffix}"), Vec::new(), ty.clone()));
    if mutable {
        methods.push(method(&format!("set{suffix}"), vec![ty], JType::primitive("void")));
    }
}

/// Reads a property with a written type that resolves; gives back the name of one that is left
/// out and may be called like a function.
fn property_member(member: &SyntaxNode, inner: &TypeScope, exists: Exists<'_>, fields: &mut Vec<JvmField>, methods: &mut Vec<JvmMethod>) -> Option<Unresolved> {
    let variable = child(member, "variableDeclaration")?;
    let name = text(child(variable, SIMPLE).unwrap_or(variable));
    let declared = child(variable, "type");
    let Some(ty) = declared.and_then(|ty| written(ty, inner, exists)) else {
        let callable = match declared {
            Some(written) => find(written, "functionType").is_some(),
            None => child(member, "expression").is_some_and(is_function_value),
        };
        return callable.then(|| callable_property(name));
    };
    property(&name, ty, has_token(member, "var"), fields, methods);
    None
}

/// A constructor property of a function type, which is not read and may be called by its name.
fn unread_callable_parameter(parameter: &SyntaxNode) -> Option<Unresolved> {
    let held = has_token(parameter, "val") || has_token(parameter, "var");
    let function = child(parameter, "type").is_some_and(|ty| find(ty, "functionType").is_some());
    (held && function).then(|| callable_property(text(child(parameter, SIMPLE).unwrap_or(parameter))))
}

/// A property left out under its name, which a call with any number of arguments may reach.
fn callable_property(name: String) -> Unresolved {
    Unresolved { name, arity: Arity { least: 0, most: None } }
}

/// Whether the expression is a lambda or a reference to a function.
fn is_function_value(expression: &SyntaxNode) -> bool {
    let mut value = expression;
    while value.kind != "functionLiteral" && value.kind != "callableReference" {
        let [only] = value.children.as_slice() else { return false };
        value = only;
    }
    true
}

/// A member function that a source can call: read, or left out under its name.
fn function(member: &SyntaxNode, inner: &TypeScope, exists: Exists<'_>) -> Option<Result<JvmMethod, Unresolved>> {
    if is_hidden(member) {
        return None;
    }
    Some(signature(member, inner, exists).ok_or_else(|| {
        let parameters: Vec<&SyntaxNode> = children(member, "functionValueParameters")
            .into_iter()
            .flat_map(|list| children(list, "functionValueParameter"))
            .collect();
        Unresolved { name: text(child(member, "identifier").unwrap_or(member)), arity: arity(&parameters) }
    }))
}

/// A member function whose parameters all have a resolved type, and whose return type is written
/// or is `void` for a block body.
fn signature(member: &SyntaxNode, inner: &TypeScope, exists: Exists<'_>) -> Option<JvmMethod> {
    let name = text(child(member, "identifier").unwrap_or(member));
    let mut params = Vec::new();
    for list in children(member, "functionValueParameters") {
        for holder in children(list, "functionValueParameter") {
            params.push(find(holder, "type").and_then(|ty| written(ty, inner, exists))?);
        }
    }
    let returns = match child(member, "type") {
        Some(declared) => written(declared, inner, exists),
        None => find(member, "functionBody").filter(|body| child(body, "block").is_some()).map(|_| JType::primitive("void")),
    }?;
    let mut found = method(&name, params, returns);
    found.annotations = annotations(member, inner, exists);
    if child(member, "functionModifierList").is_some_and(is_suspend) {
        found.access |= SUSPEND;
    }
    Some(found)
}

/// Whether the function is deprecated at the `HIDDEN` level, which no source can call: it is kept
/// for compiled callers only, and a call by its name reaches another declaration.
fn is_hidden(node: &SyntaxNode) -> bool {
    if node.kind == "valueArgument" {
        let written: String = text(node).chars().filter(|c| !c.is_whitespace()).collect();
        return written.ends_with("DeprecationLevel.HIDDEN") || written == "level=HIDDEN";
    }
    node.kind != "functionBody" && node.children.iter().any(is_hidden)
}

/// The qualified names of the annotations in the modifiers of a class or a function. One with a
/// use-site target, such as `@get:`, annotates something else, so it is left out.
fn annotations(declaration: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>) -> Vec<String> {
    declaration
        .children
        .iter()
        .filter(|part| matches!(part.kind.as_str(), "modifierList" | "functionModifierList"))
        .flat_map(|list| children(list, "annotations"))
        .flat_map(|group| group.children.iter())
        .filter(|written| child(written, "annotationUseSiteTarget").is_none())
        .flat_map(|written| match written.kind.as_str() {
            "annotation" => vec![written],
            "annotationList" => children(written, "unescapedAnnotation"),
            _ => Vec::new(),
        })
        .map(|one| annotation_name(one, scope, exists))
        // Its meaning is in its allow lists, and values of Kotlin annotations are not read.
        .filter(|name| name != RESTRICTED_API)
        .collect()
}

/// The full name of one annotation, or the name as written when nothing resolves it.
fn annotation_name(annotation: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>) -> String {
    let name: String = annotation
        .children
        .iter()
        .take_while(|part| !matches!(part.kind.as_str(), "typeArguments" | "valueArguments"))
        .map(text)
        .collect();
    let name: String = name.chars().filter(|c| !c.is_whitespace() && *c != '@').collect();
    let segments: Vec<&str> = name.split('.').collect();
    match scope.resolve(exists, &segments).or_else(|| scope.single_import(&name)) {
        // Kotlin's default imports put its own `Deprecated` before the one of `java.lang`.
        Some(found) if found == "java.lang.Deprecated" && name == "Deprecated" => "kotlin.Deprecated".to_owned(),
        Some(found) => found,
        None => name,
    }
}

/// Whether the modifier list holds the `suspend` modifier.
fn is_suspend(list: &SyntaxNode) -> bool {
    (list.kind == "functionModifier" && text(list) == "suspend") || list.children.iter().any(is_suspend)
}
