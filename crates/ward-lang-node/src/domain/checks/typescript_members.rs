//! The checks of the signatures of TypeScript members: a method that returns `this` but names its
//! class, and overloads that one signature with an optional or a union parameter could replace.

use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text, visits};

const ELEMENT: &str = "classElement";
const MEMBER: &str = "propertyMemberDeclaration";
const CALL: &str = "callSignature";
const BODY: &str = "functionBody";

fn child<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find(|part| part.kind == kind)
}

fn is_static(member: &SyntaxNode) -> bool {
    child(member, "propertyMemberBase").is_some_and(|base| leaves(base).iter().any(|token| token.kind == "'static'"))
}

/// The return statements of a body, without those of the functions nested in it.
fn own_returns<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    for part in &node.children {
        match part.kind.as_str() {
            "returnStatement" => found.push(part),
            BODY | "anonymousFunction" | "classTail" => {}
            _ => own_returns(part, found),
        }
    }
}

fn returns_this(statement: &SyntaxNode) -> bool {
    child(statement, "expressionSequence").is_some_and(|value| text(value) == "this")
}

fn return_type(call: &SyntaxNode) -> Option<&SyntaxNode> {
    child(call, "typeAnnotation").and_then(|annotation| child(annotation, "type_"))
}

/// A method whose declared return type is its own class and that returns nothing but `this`: a
/// subclass would then inherit a method that returns the parent type, where `this` keeps the
/// type of the receiver.
#[must_use]
pub fn explicit_class_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| kind == "classDeclaration")
        .into_iter()
        .filter_map(|visit| Some((child(visit.node, "identifier").map(text)?, visit.node)))
        .flat_map(|(class_name, class)| {
            let tail = child(class, "classTail");
            tail.iter()
                .flat_map(|tail| tail.children.iter().filter(|part| part.kind == ELEMENT))
                .filter_map(|element| child(element, MEMBER))
                .filter(|member| !is_static(member))
                .filter_map(|member| {
                    let kind = return_type(child(member, CALL)?)?;
                    let mut returns = Vec::new();
                    own_returns(child(member, BODY)?, &mut returns);
                    (text(kind) == class_name && !returns.is_empty() && returns.iter().all(|statement| returns_this(statement)))
                        .then_some(kind.span)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// One overload signature: its name and what tells it from the others.
struct Signature<'t> {
    name: String,
    call: &'t SyntaxNode,
}

fn function_signature(element: &SyntaxNode) -> Option<Signature<'_>> {
    let function = child(child(element, "statement")?, "functionDeclaration")?;
    child(function, BODY).is_none().then_some(())?;
    Some(Signature { name: text(child(function, "identifier")?), call: child(function, CALL)? })
}

fn method_signature(element: &SyntaxNode) -> Option<Signature<'_>> {
    let member = child(element, MEMBER)?;
    child(member, BODY).is_none().then_some(())?;
    let name = format!("{}{}", child(member, "propertyMemberBase").map(text).unwrap_or_default(), text(child(member, "propertyName")?));
    Some(Signature { name, call: child(member, CALL)? })
}

/// The parameters of a signature as (name with its marks, type).
fn parameters(call: &SyntaxNode) -> Option<Vec<(String, String)>> {
    if child(call, "typeParameters").is_some() {
        return None;
    }
    let list = child(call, "parameterList")?;
    list.children
        .iter()
        .filter(|part| part.kind == "parameter")
        .map(|parameter| {
            let inner = parameter.children.first()?;
            let name = format!("{}:{}", inner.kind, child(inner, "identifierOrPattern").map(text)?);
            let kind = child(inner, "typeAnnotation").map(text).unwrap_or_default();
            Some((name, kind))
        })
        .collect()
}

fn returned(call: &SyntaxNode) -> String {
    return_type(call).map(text).unwrap_or_default()
}

/// Whether one signature could replace both: the parameters are the same but for the type of one,
/// or the later has one more parameter at the end.
fn can_unify(first: &SyntaxNode, second: &SyntaxNode) -> bool {
    let (Some(a), Some(b)) = (parameters(first), parameters(second)) else {
        return false;
    };
    if returned(first) != returned(second) {
        return false;
    }
    if a.len() == b.len() {
        let differing = a.iter().zip(&b).filter(|(left, right)| left != right).count();
        let same_names = a.iter().zip(&b).all(|(left, right)| left.0 == right.0);
        return differing == 1 && same_names;
    }
    let (short, long) = if a.len() < b.len() { (&a, &b) } else { (&b, &a) };
    long.len() == short.len() + 1 && short.iter().zip(long.iter()).all(|(left, right)| left == right)
}

fn overloads_of<'t>(parent: &'t SyntaxNode, kind: &str, read: fn(&'t SyntaxNode) -> Option<Signature<'t>>) -> Vec<Span> {
    let signatures: Vec<Option<Signature<'t>>> =
        parent.children.iter().filter(|part| part.kind == kind).map(read).collect();
    signatures
        .windows(2)
        .filter_map(|pair| match pair {
            [Some(first), Some(second)] if first.name == second.name && can_unify(first.call, second.call) => {
                Some(second.call.span)
            }
            _ => None,
        })
        .collect()
}

/// A signature of an overload list that merges with the one before it into one signature with a
/// union type or an optional parameter.
#[must_use]
pub fn unifiable_signatures(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    let mut found: Vec<Span> = visits(root, &|kind| kind == "classTail")
        .into_iter()
        .flat_map(|visit| overloads_of(visit.node, ELEMENT, method_signature))
        .chain(
            visits(root, &|kind| kind == "sourceElements")
                .into_iter()
                .flat_map(|visit| overloads_of(visit.node, "sourceElement", function_signature)),
        )
        .collect();
    found.sort_by_key(Span::start_offset);
    found
}
