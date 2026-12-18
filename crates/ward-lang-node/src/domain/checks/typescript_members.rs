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

/// The types a getter and a setter of one name may not differ by when both are written with one.
const PRIMITIVE_KEYWORDS: [&str; 5] = ["string", "number", "boolean", "bigint", "symbol"];

/// One accessor of a class or of an interface: its name, whether it reads, the keyword type it
/// declares and the span of that annotation.
struct Accessor {
    name: String,
    is_static: bool,
    reads: bool,
    keyword: Option<String>,
    annotation: Option<Span>,
}

fn first_descendant<'t>(node: &'t SyntaxNode, kind: &str) -> Option<&'t SyntaxNode> {
    node.children.iter().find_map(|part| if part.kind == kind { Some(part) } else { first_descendant(part, kind) })
}

/// The accessor of a member of a class (`element`) or of an interface (`typeMember`), if it is one.
fn accessor_of(member: &SyntaxNode) -> Option<Accessor> {
    let (holder, is_static) = match member.kind.as_str() {
        ELEMENT => {
            let declaration = child(member, MEMBER)?;
            let holder = child(declaration, "getAccessor").or_else(|| child(declaration, "setAccessor"))?;
            (holder, is_static(declaration))
        }
        "typeMember" => (member, false),
        _ => return None,
    };
    let reads = holder.kind == "getAccessor" || child(holder, "getter").is_some();
    if !reads && child(holder, "setter").is_none() && holder.kind != "setAccessor" {
        return None;
    }
    let name = text(first_descendant(holder, "classElementName")?);
    let annotation = if reads { child(holder, "typeAnnotation") } else { first_descendant(holder, "typeAnnotation") };
    let keyword = annotation
        .map(|part| text(part).trim_start_matches(':').to_owned())
        .filter(|written| PRIMITIVE_KEYWORDS.contains(&written.as_str()));
    Some(Accessor { name, is_static, reads, keyword, annotation: annotation.map(|part| part.span) })
}

/// The return type of a getter that names another primitive type than the parameter of the setter
/// of the same name: `box.value = box.value` would then not type-check.
#[must_use]
pub fn unrelated_accessor_types(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Span> {
    visits(root, &|kind| matches!(kind, "classTail" | "typeMemberList"))
        .into_iter()
        .flat_map(|visit| {
            let accessors: Vec<Accessor> = visit.node.children.iter().filter_map(accessor_of).collect();
            accessors
                .iter()
                .filter(|getter| getter.reads)
                .filter_map(|getter| {
                    let setter = accessors.iter().find(|other| {
                        !other.reads && other.name == getter.name && other.is_static == getter.is_static
                    })?;
                    let (read, written) = (getter.keyword.as_ref()?, setter.keyword.as_ref()?);
                    (read != written).then_some(getter.annotation).flatten()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
