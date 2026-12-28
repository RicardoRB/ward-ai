//! The access flags and annotations written in front of a declaration.
use super::model::{ABSTRACT, AnnotationValues, COMPATIBLE_WITH, FINAL, NULLABLE_BOUND, PRIVATE, PROTECTED, PUBLIC, STATIC};
use super::jtype::JType;
use super::scope::{Exists, TypeScope};
use super::syntax::{child, children, find, has_token, name_of, text};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) fn flags(modifiers: &[&SyntaxNode]) -> u16 {
    modifiers
        .iter()
        .filter(|modifier| find(modifier, "annotation").is_none())
        .map(|modifier| match text(modifier).as_str() {
            "public" => PUBLIC,
            "private" => PRIVATE,
            "protected" => PROTECTED,
            "static" => STATIC,
            "final" => FINAL,
            "abstract" => ABSTRACT,
            _ => 0,
        })
        .fold(0, |all, flag| all | flag)
}

pub(super) fn has(modifiers: &[&SyntaxNode], word: &str) -> bool {
    modifiers.iter().filter(|modifier| find(modifier, "annotation").is_none()).any(|modifier| text(modifier) == word)
}

/// The qualified names of the annotations, a name that resolves to no class kept as written.
pub(super) fn annotations(modifiers: &[&SyntaxNode], scope: &TypeScope, exists: Exists<'_>) -> Vec<String> {
    annotation_nodes(modifiers).into_iter().map(|annotation| qualified(annotation, scope, exists)).collect()
}

/// The qualified names of every annotation of a formal parameter of type `ty`: those of its
/// modifiers and the type-use ones of its type, not those of a type argument, which say nothing of
/// the parameter. A type variable whose bound admits null is marked so too.
pub(super) fn parameter_annotations(formal: &SyntaxNode, ty: Option<&JType>, scope: &TypeScope, exists: Exists<'_>) -> Vec<String> {
    let mut found: Vec<String> = declared_below(formal).into_iter().map(|annotation| qualified(annotation, scope, exists)).collect();
    if matches!(ty, Some(JType::Var(name)) if scope.admits_null(name)) {
        found.push(NULLABLE_BOUND.to_owned());
    }
    found
}

/// The type variables the `typeParameters` of `declaration` bound by a type that admits null: a
/// `@Nullable` one, or a variable that does.
pub(super) fn null_admitting(declaration: &SyntaxNode, scope: &TypeScope) -> Vec<String> {
    let mut admitting: Vec<String> = Vec::new();
    let parameters = child(declaration, "typeParameters").map(|list| children(list, "typeParameter")).unwrap_or_default();
    for parameter in parameters {
        let bounds = child(parameter, "typeBound").map(|bound| children(bound, "typeType")).unwrap_or_default();
        let admits = bounds.into_iter().map(text).any(|name| scope.admits_null(&name) || admitting.contains(&name));
        // The grammar puts the annotation of a bound after `extends`, not inside its type.
        if admits || declared_below(parameter).into_iter().any(is_nullable) {
            admitting.push(name_of(parameter));
        }
    }
    admitting
}

fn is_nullable(annotation: &SyntaxNode) -> bool {
    child(annotation, "qualifiedName").map(text).is_some_and(|name| name.rsplit('.').next() == Some("Nullable"))
}

/// The annotations at or below `node`, outside type arguments.
fn declared_below(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    node.children
        .iter()
        .flat_map(|part| match part.kind.as_str() {
            "annotation" => vec![part],
            "typeArguments" => Vec::new(),
            _ => declared_below(part),
        })
        .collect()
}

fn annotation_nodes<'a>(modifiers: &[&'a SyntaxNode]) -> Vec<&'a SyntaxNode> {
    modifiers.iter().filter_map(|modifier| find(modifier, "annotation")).collect()
}

fn qualified(annotation: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>) -> String {
    let written = child(annotation, "qualifiedName").map(text).unwrap_or_default();
    let segments: Vec<&str> = written.split('.').collect();
    scope.resolve(exists, &segments).or_else(|| scope.single_import(&written)).unwrap_or(written)
}

/// The element values written in the annotations, by `<annotation>#<element>`; `value` is the
/// element of a lone value.
pub(super) fn annotation_values(modifiers: &[&SyntaxNode], scope: &TypeScope, exists: Exists<'_>) -> AnnotationValues {
    let mut values = AnnotationValues::new();
    annotation_nodes(modifiers).into_iter().for_each(|annotation| read_annotation(annotation, scope, exists, &mut values));
    values
}

/// The `@CompatibleWith` value of a parameter written with `modifiers`, empty text for none.
pub(super) fn compatible_with(modifiers: &[&SyntaxNode], scope: &TypeScope, exists: Exists<'_>) -> String {
    let mut values = annotation_values(modifiers, scope, exists);
    values.remove(&format!("{COMPATIBLE_WITH}#value")).and_then(|found| found.into_iter().next()).unwrap_or_default()
}

fn read_annotation(annotation: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>, values: &mut AnnotationValues) {
    let name = qualified(annotation, scope, exists);
    let fields = child(annotation, "annotationFieldValues").map(|list| children(list, "annotationFieldValue")).unwrap_or_default();
    for field in fields {
        let element = child(field, "identifier").map_or_else(|| "value".to_owned(), text);
        let mut found = Vec::new();
        for value in children(field, "annotationValue") {
            read_value(value, scope, exists, &mut found, values);
        }
        values.entry(format!("{name}#{element}")).or_default().extend(found);
    }
}

/// Adds the constants, class names and enum constant names of an element value to `into`.
fn read_value(value: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>, into: &mut Vec<String>, values: &mut AnnotationValues) {
    if let Some(nested) = child(value, "annotation") {
        return read_annotation(nested, scope, exists, values);
    }
    let parts = children(value, "annotationValue");
    if !parts.is_empty() || has_token(value, "{") {
        return parts.into_iter().for_each(|part| read_value(part, scope, exists, into, values));
    }
    into.extend(value.children.first().map(|expression| constant_text(expression, scope, exists)));
}

/// How 0.12.x read an element value: a string unescaped, a class literal as the class, anything
/// else (an enum constant or a number) as the last name written.
// shortcut: a concatenation or a constant reference is read as its last name, not evaluated.
fn constant_text(expression: &SyntaxNode, scope: &TypeScope, exists: Exists<'_>) -> String {
    let written = text(expression);
    if let Some(string) = written.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
        return unescape(string);
    }
    if let Some(class) = written.strip_suffix(".class") {
        let segments: Vec<&str> = class.split('.').collect();
        return scope.resolve(exists, &segments).unwrap_or_else(|| class.to_owned());
    }
    written.rsplit('.').next().unwrap_or_default().to_owned()
}

fn unescape(string: &str) -> String {
    let mut out = String::new();
    let mut chars = string.chars();
    while let Some(each) = chars.next() {
        if each != '\\' {
            out.push(each);
            continue;
        }
        out.push(match chars.next() {
            Some('n') => '\n',
            Some('t') => '\t',
            Some(other) => other,
            None => each,
        });
    }
    out
}
