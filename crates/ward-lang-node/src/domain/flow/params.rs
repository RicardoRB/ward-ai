//! The flow sites at the entry of a function, as `NodeParameterSites` finds them: its decorated
//! parameters, the request members that a parameter typed `Request` destructures, and every other
//! parameter that carries `#parameter`, for a rule that has no request to start from. Every
//! parameter's type is recorded for the receiver types of later calls.

use super::shapes::plain_site;
use super::syntax::{bindings, parameter_list};
use super::types::NodeTypes;
use crate::domain::syntax::{first_of, parts, text};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind, SyntaxNode};

/// The annotation of a destructured Express request member.
const EXPRESS_REQUEST: &str = "express-request";
/// The annotation of every parameter that is not a request or a response (the entry
/// `name = "#parameter"` of a taint specification reads it).
pub const ANY: &str = "#parameter";
/// The names of the framework objects of a handler, which are not values of the caller.
const NOT_INPUT: [&str; 5] = ["req", "res", "request", "response", "next"];
const NOT_BINDINGS: [&str; 4] = [
    "decoratorList",
    "decorator",
    "typeAnnotation",
    "accessibilityModifier",
];
const REQUEST_MEMBERS: [&str; 5] = ["query", "params", "body", "headers", "cookies"];

/// The decorated parameters of `function`, recording every parameter's type in `types`.
pub(super) fn parameter_sites(
    function: Option<&SyntaxNode>,
    types: &mut NodeTypes,
) -> Vec<FlowSite> {
    let mut found = Vec::new();
    let Some(list) = function.and_then(parameter_list) else {
        return found;
    };
    let mut formals = Vec::new();
    formals_in(list, &mut formals);
    for formal in formals {
        parameter(formal, types, &mut found);
    }
    found
}

fn parameter(formal: &SyntaxNode, types: &mut NodeTypes, found: &mut Vec<FlowSite>) {
    let names: Vec<&SyntaxNode> = formal
        .children
        .iter()
        .filter(|child| !NOT_BINDINGS.contains(&child.kind.as_str()))
        .flat_map(bindings)
        .collect();
    let Some(first) = names.first() else {
        return;
    };
    let name = text(first);
    types.declare_parameter(&name, formal);
    let decorators = decorators_of(formal);
    if is_request(formal) {
        for member in names.iter().map(|name| text(name)) {
            if REQUEST_MEMBERS.contains(&member.as_str()) {
                let mut site =
                    plain_site(FlowSiteKind::Parameter, member, "", Vec::new(), formal.span);
                site.annotations = vec![EXPRESS_REQUEST.to_owned()].into();
                found.push(site);
            }
        }
    }
    if !decorators.is_empty() {
        let mut site = plain_site(FlowSiteKind::Parameter, name, "", Vec::new(), formal.span);
        site.annotations = decorators.into();
        found.push(site);
    }
    for binding in names.iter().map(|name| text(name)) {
        if !NOT_INPUT.contains(&binding.as_str()) && !is_request(formal) {
            let mut site =
                plain_site(FlowSiteKind::Parameter, binding, "", Vec::new(), formal.span);
            site.annotations = vec![ANY.to_owned()].into();
            found.push(site);
        }
    }
}

fn is_request(formal: &SyntaxNode) -> bool {
    first_of(&parts(formal), "typeAnnotation").is_some_and(|annotation| {
        let written = text(annotation);
        let bare = written.strip_prefix(':').unwrap_or(&written);
        matches!(java_trim(bare), "Request" | "express.Request")
    })
}

/// `text` without the leading and trailing characters up to a space, like `String#trim`.
fn java_trim(text: &str) -> &str {
    text.trim_matches(|character: char| character <= ' ')
}

fn formals_in<'t>(node: &'t SyntaxNode, found: &mut Vec<&'t SyntaxNode>) {
    for child in &node.children {
        if matches!(
            child.kind.as_str(),
            "formalParameterArg" | "requiredParameter" | "optionalParameter"
        ) {
            found.push(child);
        } else {
            formals_in(child, found);
        }
    }
}

fn decorators_of(formal: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    for child in &formal.children {
        if child.kind == "decoratorList" {
            found.extend(child.children.iter().map(decorator_name));
        } else if child.kind == "decorator" {
            found.push(decorator_name(child));
        }
    }
    found
}

/// The name of a decorator, without its `@` and its argument list.
fn decorator_name(decorator: &SyntaxNode) -> String {
    let bare = text(decorator).replace('@', "");
    let cut = bare.find('(').map_or(bare.as_str(), |at| &bare[..at]);
    java_trim(cut).to_owned()
}
