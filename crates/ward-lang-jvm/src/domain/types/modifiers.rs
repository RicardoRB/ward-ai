//! The access flags and annotations written in front of a declaration.
use super::model::{ABSTRACT, AnnotationValues, COMPATIBLE_WITH, FINAL, PRIVATE, PROTECTED, PUBLIC, STATIC};
use super::scope::{Exists, TypeScope};
use super::syntax::{child, children, find, has_token, text};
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
