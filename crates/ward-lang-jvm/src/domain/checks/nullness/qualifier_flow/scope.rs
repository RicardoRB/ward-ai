//! The type qualifiers a file declares and where it applies them. A qualifier is an annotation
//! declared in the file and marked `@TypeQualifier`; an annotation from another file or a jar is
//! not known to be one, so it is not used.

use super::when::When;
use crate::domain::checks::nullness::null_flow::scope::{method_key, type_of};
use crate::domain::checks::nullness::null_flow::syntax::{annotations, descendants, first, simple_name};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text, visits};

const IDENTIFIER: &str = "identifier";
const WHEN: &str = "when";

/// What a declaration says for each qualifier, by qualifier name.
pub(super) type Applied = BTreeMap<String, When>;

/// A type qualifier: its simple name, whether it has no `when` element (so every unknown value
/// counts against it), and the `when` of an application that does not give one.
#[derive(Debug, Clone)]
pub(super) struct Qualifier {
    pub name: String,
    pub strict: bool,
    pub default_when: When,
}

/// What a method declares for each qualifier: on its return value and on each parameter.
#[derive(Debug, Clone, Default)]
pub(super) struct Method {
    pub returns: Applied,
    pub parameters: Vec<Applied>,
    /// Whether the body only hands a parameter back, which is how a value is given the
    /// qualifier of the return.
    pub coerces: bool,
}

/// The qualifiers by simple name, the methods by key `Type#name(count)`, and what each field is
/// declared as, by `Type#name`.
pub(super) struct QualifierScope {
    pub qualifiers: BTreeMap<String, Qualifier>,
    pub methods: BTreeMap<String, Method>,
    pub fields: BTreeMap<String, Applied>,
}

impl QualifierScope {
    /// Reads the qualifiers and their uses from `root`.
    pub(super) fn of(root: &SyntaxNode) -> Self {
        let qualifiers = qualifiers(root);
        if qualifiers.is_empty() {
            return Self {
                qualifiers,
                methods: BTreeMap::new(),
                fields: BTreeMap::new(),
            };
        }
        Self {
            methods: methods(root, &qualifiers),
            fields: fields(root, &qualifiers),
            qualifiers,
        }
    }
}

/// The annotations declared in `root` that are marked as type qualifiers.
fn qualifiers(root: &SyntaxNode) -> BTreeMap<String, Qualifier> {
    let mut out = BTreeMap::new();
    for visit in visits(root, &|kind| kind == "annotationTypeDeclaration") {
        let marked = holder(&visit.ancestors).is_some_and(|holder| {
            annotations(holder)
                .into_iter()
                .any(|note| simple_name(note) == "TypeQualifier")
        });
        let elements = elements(visit.node);
        if marked && !elements.iter().any(|e| element_name(e) == "value") {
            let name = first(visit.node, IDENTIFIER).map(text).unwrap_or_default();
            out.insert(name.clone(), qualifier(name, &elements));
        }
    }
    out
}

fn qualifier(name: String, elements: &[&SyntaxNode]) -> Qualifier {
    let when = elements.iter().find(|e| element_name(e) == WHEN);
    let default_when = when.and_then(|e| default_of(e)).unwrap_or(When::Always);
    Qualifier {
        name,
        strict: when.is_none(),
        default_when,
    }
}

fn default_of(element: &SyntaxNode) -> Option<When> {
    descendants(element)
        .into_iter()
        .find(|node| node.kind == "defaultValue")
        .and_then(|value| When::parse(&text(value).replace("default", "")))
}

fn elements(declaration: &SyntaxNode) -> Vec<&SyntaxNode> {
    descendants(declaration)
        .into_iter()
        .filter(|node| node.kind == "annotationMethodRest")
        .collect()
}

fn element_name(element: &SyntaxNode) -> String {
    first(element, IDENTIFIER).map(text).unwrap_or_default()
}

/// The innermost type declaration or class body entry among `ancestors`.
fn holder<'a>(ancestors: &[&'a SyntaxNode]) -> Option<&'a SyntaxNode> {
    ancestors
        .iter()
        .rev()
        .find(|node| node.kind == "typeDeclaration" || node.kind == "classBodyDeclaration")
        .copied()
}

/// What the annotations of a declaration say for each qualifier.
fn applied(notes: &[&SyntaxNode], known: &BTreeMap<String, Qualifier>) -> Applied {
    let mut out = Applied::new();
    for note in notes {
        if let Some(qualifier) = known.get(&simple_name(note))
            && let Some(when) = when_of(note, qualifier)
        {
            out.insert(qualifier.name.clone(), when);
        }
    }
    out
}

fn when_of(note: &SyntaxNode, qualifier: &Qualifier) -> Option<When> {
    let given = descendants(note)
        .into_iter()
        .filter(|node| node.kind == "annotationFieldValue")
        .find(|node| element_name(node) == WHEN);
    match given {
        None => Some(qualifier.default_when),
        Some(given) => first(given, "annotationValue").and_then(|value| When::parse(&text(value))),
    }
}

/// What the annotations on the declaration that holds `visit` say.
fn applied_on(visit: &Visit<'_>, known: &BTreeMap<String, Qualifier>) -> Applied {
    holder(&visit.ancestors)
        .map(|entry| applied(&annotations(entry), known))
        .unwrap_or_default()
}

/// What each method declares, by key; a key that two methods share is left out.
fn methods(root: &SyntaxNode, known: &BTreeMap<String, Qualifier>) -> BTreeMap<String, Method> {
    let mut out = BTreeMap::new();
    let mut repeated = BTreeSet::new();
    for visit in visits(root, &|kind| {
        kind == "methodDeclaration" || kind == "constructorDeclaration"
    }) {
        let key = method_key(&visit);
        if out.insert(key.clone(), method(&visit, known)).is_some() {
            repeated.insert(key);
        }
    }
    for key in &repeated {
        out.remove(key);
    }
    out
}

fn method(visit: &Visit<'_>, known: &BTreeMap<String, Qualifier>) -> Method {
    let parameters = descendants(visit.node)
        .into_iter()
        .filter(|node| node.kind == "formalParameter")
        .map(|param| applied(&annotations(param), known))
        .collect();
    Method {
        returns: applied_on(visit, known),
        parameters,
        coerces: returns_parameter(visit.node),
    }
}

/// `return value;`, or `T copy = value; return copy;`, for a parameter `value`.
fn returns_parameter(method: &SyntaxNode) -> bool {
    let names: Vec<String> = descendants(method)
        .into_iter()
        .filter(|node| node.kind == "formalParameter")
        .filter_map(|param| first(param, "variableDeclaratorId").map(text))
        .collect();
    let Some(block) = first(method, "methodBody").and_then(|body| first(body, "block")) else {
        return false;
    };
    let statements: Vec<String> = block
        .children
        .iter()
        .filter(|child| child.kind == "blockStatement")
        .map(text)
        .collect();
    names.iter().any(|name| match statements.as_slice() {
        [only] => *only == format!("return{name};"),
        [copy, back] => back
            .strip_prefix("return")
            .and_then(|rest| rest.strip_suffix(';'))
            .is_some_and(|local| declares_copy(block, local, name) && copy.ends_with(&format!("={name};"))),
        _ => false,
    })
}

/// Whether the first statement of the block declares `local` with the value `name`.
fn declares_copy(block: &SyntaxNode, local: &str, name: &str) -> bool {
    let written = format!("{local}={name}");
    block
        .children
        .iter()
        .find(|child| child.kind == "blockStatement")
        .is_some_and(|first| descendants(first).into_iter().any(|node| node.kind == "variableDeclarator" && text(node) == written))
}

/// What each field declares, by `Type#name`.
fn fields(root: &SyntaxNode, known: &BTreeMap<String, Qualifier>) -> BTreeMap<String, Applied> {
    let mut out = BTreeMap::new();
    for visit in visits(root, &|kind| kind == "fieldDeclaration") {
        let type_name = type_of(&visit.ancestors);
        let declared = applied_on(&visit, known);
        for id in descendants(visit.node)
            .into_iter()
            .filter(|node| node.kind == "variableDeclaratorId")
        {
            out.insert(format!("{type_name}#{}", text(id)), declared.clone());
        }
    }
    out
}
