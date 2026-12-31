//! `swift-discouraged-optional-boolean`: a `Bool?` type, left out of the signature of a method that
//! is the exact witness of a requirement of a standard library protocol the type conforms to, and
//! of the type of an `override` property that can be set, because the author cannot change either.
//!
//! Only the file is read. The type conforms when the protocol is in the lineage of the types that
//! the file says its name inherits, so the conformance may stand on the type, on any extension of
//! it, or on a superclass or a refining protocol declared in the file. `override` alone proves
//! nothing of a method or a get-only property: an override may widen a parameter to an optional or narrow an optional result, and the
//! file does not show the overridden declaration, so an override is silent only when the lineage
//! makes it such a witness.
use super::inheritance::{Supertypes, file_supertypes, lineage, members, supertypes, type_declarations, type_name};
use super::trees::{child, children, compact, descendants, has_token, leaves, token};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::Shape;

/// A written `Bool?`.
static OPTIONAL_BOOL: LazyLock<Option<Shape>> = LazyLock::new(|| Shape::parse("(type_ #Bool '?')").ok());

/// The type a requirement takes for one parameter.
enum Accepted {
    /// One of these types, written without spaces.
    OneOf(&'static [&'static str]),
    /// A key type that the conforming type picks, which is not optional.
    Key,
}

struct Requirement {
    protocol: &'static str,
    method: &'static str,
    parameters: &'static [(&'static str, Accepted)],
    result: Option<&'static str>,
    may_be_async: bool,
}

const fn requirement(
    protocol: &'static str,
    method: &'static str,
    parameters: &'static [(&'static str, Accepted)],
    result: Option<&'static str>,
) -> Requirement {
    Requirement { protocol, method, parameters, result, may_be_async: false }
}

const fn asynchronous(method: &'static str, parameters: &'static [(&'static str, Accepted)]) -> Requirement {
    Requirement { protocol: "AsyncIteratorProtocol", method, parameters, result: Some("Bool?"), may_be_async: true }
}

const BOOL_TYPE: Accepted = Accepted::OneOf(&["Bool.Type"]);
const MEMBER: Accepted = Accepted::OneOf(&["Bool", "Element"]);

const REQUIREMENTS: &[Requirement] = &[
    requirement(
        "KeyedEncodingContainerProtocol",
        "encodeIfPresent",
        &[("_", Accepted::OneOf(&["Bool?"])), ("forKey", Accepted::Key)],
        None,
    ),
    requirement(
        "KeyedDecodingContainerProtocol",
        "decodeIfPresent",
        &[("_", BOOL_TYPE), ("forKey", Accepted::Key)],
        Some("Bool?"),
    ),
    requirement("UnkeyedDecodingContainer", "decodeIfPresent", &[("_", BOOL_TYPE)], Some("Bool?")),
    requirement("IteratorProtocol", "next", &[], Some("Bool?")),
    asynchronous("next", &[]),
    asynchronous("next", &[("isolation", Accepted::OneOf(&["isolated(anyActor)?"]))]),
    requirement("SetAlgebra", "remove", &[("_", MEMBER)], Some("Bool?")),
    requirement("SetAlgebra", "update", &[("with", MEMBER)], Some("Bool?")),
];

/// The `Bool?` types of the file that the author can change, in document order.
#[must_use]
pub fn discouraged_optional_boolean(root: &SyntaxNode) -> Vec<Span> {
    let Some(shape) = OPTIONAL_BOOL.as_ref() else {
        return Vec::new();
    };
    let mut found = Vec::new();
    optional_booleans(root, shape, &mut found);
    if !found.is_empty() {
        let mut required = required_signatures(root);
        required.extend(overridden_settable_types(root));
        found.retain(|span| !required.contains(span));
    }
    found
}

fn optional_booleans(node: &SyntaxNode, shape: &Shape, found: &mut Vec<Span>) {
    if node.kind == "type_" && shape.matches(node) {
        found.push(node.span);
    }
    node.children.iter().for_each(|child| optional_booleans(child, shape, found));
}

/// The spans of the types of the `override` properties that can be set: a settable property keeps
/// the type it overrides.
fn overridden_settable_types(root: &SyntaxNode) -> Vec<Span> {
    descendants(root, "variable_declaration")
        .into_iter()
        .filter(|declaration| {
            child(declaration, "variable_declaration_head")
                .and_then(|head| child(head, "declaration_modifiers"))
                .is_some_and(|modifiers| has_token(modifiers, "override"))
                && settable(declaration)
        })
        .flat_map(|declaration| {
            declaration
                .children
                .iter()
                .filter(|part| part.kind == "type_annotation")
                .flat_map(|annotation| descendants(annotation, "type_"))
                .map(|node| node.span)
        })
        .collect()
}

/// Whether the property has a setter or observers. The frontend reads observers after a type with no
/// initializer as a code block of calls to `willSet` and `didSet`.
fn settable(declaration: &SyntaxNode) -> bool {
    let observes = |statement: &SyntaxNode| {
        matches!(leaves(statement).first().and_then(|leaf| token(leaf)), Some("willSet" | "didSet"))
    };
    !descendants(declaration, "setter_clause").is_empty()
        || child(declaration, "code_block")
            .and_then(|block| child(block, "statements"))
            .is_some_and(|statements| descendants(statements, "statement").into_iter().any(observes))
}

/// A method of a type whose signature is the one of some requirements.
struct Candidate<'a> {
    type_name: String,
    protocols: Vec<&'static str>,
    signature: &'a SyntaxNode,
}

/// The spans of the types written in the signatures that a protocol of the type fixes.
fn required_signatures(root: &SyntaxNode) -> Vec<Span> {
    let candidates = candidates(root);
    if candidates.is_empty() {
        return Vec::new();
    }
    let table = supertypes(std::iter::once(&file_supertypes(root)));
    candidates
        .into_iter()
        .filter(|candidate| conforms(candidate, &table))
        .flat_map(|candidate| descendants(candidate.signature, "type_"))
        .map(|node| node.span)
        .collect()
}

/// Whether what the type inherits leads to one of the protocols. The type's own name does not count:
/// an extension of the protocol itself declares no witness.
fn conforms(candidate: &Candidate<'_>, table: &Supertypes) -> bool {
    table
        .get(&candidate.type_name)
        .into_iter()
        .flatten()
        .flat_map(|inherited| lineage(inherited, table))
        .any(|name| candidate.protocols.contains(&name.as_str()))
}

fn candidates(root: &SyntaxNode) -> Vec<Candidate<'_>> {
    type_declarations(root)
        .into_iter()
        .filter(|declaration| declaration.kind != "protocol_declaration")
        .filter_map(|declaration| Some((type_name(declaration)?, declaration)))
        .flat_map(|(name, declaration)| {
            members(declaration, &["function_declaration"])
                .into_iter()
                .filter_map(move |function| candidate(&name, function))
        })
        .collect()
}

fn candidate<'a>(type_name: &str, function: &'a SyntaxNode) -> Option<Candidate<'a>> {
    let method = compact(child(function, "function_name")?);
    let named = REQUIREMENTS.iter().filter(|requirement| requirement.method == method);
    let signature = child(function, "function_signature")?;
    if child(function, "generic_parameter_clause").is_some() || excluded_by_modifier(function) {
        return None;
    }
    let protocols: Vec<_> = named
        .filter(|requirement| requirement.matches(signature))
        .map(|requirement| requirement.protocol)
        .collect();
    (!protocols.is_empty()).then(|| Candidate { type_name: type_name.to_owned(), protocols, signature })
}

/// Whether the method is `static`, `class` or `private`, none of which witnesses an instance
/// requirement.
fn excluded_by_modifier(function: &SyntaxNode) -> bool {
    child(function, "function_head")
        .and_then(|head| child(head, "declaration_modifiers"))
        .is_some_and(|modifiers| ["static", "class", "private"].iter().any(|word| has_token(modifiers, word)))
}

impl Requirement {
    fn matches(&self, signature: &SyntaxNode) -> bool {
        let written: Vec<&SyntaxNode> = child(signature, "parameter_clause")
            .and_then(|clause| child(clause, "parameter_list"))
            .map(|list| children(list, "parameter").collect())
            .unwrap_or_default();
        let result = child(signature, "function_result").and_then(|result| child(result, "type_"));
        let is_async = signature.children.iter().any(|part| compact(part) == "async");
        (self.may_be_async || !is_async)
            && result.map(compact).as_deref() == self.result
            && written.len() == self.parameters.len()
            && written.iter().zip(self.parameters).all(|(parameter, (label, accepted))| fits(parameter, label, accepted))
    }
}

/// Whether `parameter` has this argument label and an accepted type, with no default argument and
/// not variadic.
fn fits(parameter: &SyntaxNode, label: &str, accepted: &Accepted) -> bool {
    let written_label = child(parameter, "external_parameter_name").or_else(|| child(parameter, "local_parameter_name"));
    if written_label.map(compact).as_deref() != Some(label)
        || child(parameter, "default_argument_clause").is_some()
        || child(parameter, "range_operator").is_some()
    {
        return false;
    }
    // the annotation is compared whole, so `inout` and attributes do not fit
    let Some(annotation) = child(parameter, "type_annotation").map(compact) else {
        return false;
    };
    let Some(written) = annotation.strip_prefix(':') else {
        return false;
    };
    match accepted {
        Accepted::OneOf(types) => types.contains(&written),
        Accepted::Key => {
            !written.ends_with(['?', '!']) && !written.starts_with("Optional<") && !written.starts_with("inout") && !written.starts_with('@')
        }
    }
}
