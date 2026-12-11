//! The KDoc checks that read the block tags of a comment: their order, the parameters they name,
//! and the tags that have a replacement. The tags come from the shared Javadoc tag reader, which
//! reads the same `@name description` rows in a KDoc comment.
use super::super::super::javadoc::tags_of;
use super::super::support::{KotlinDocs, children_of, first_name, has_no_modifier, text_of};
use super::docs::parameter_names;
use super::{visits_of, with_value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::rule::RuleMatch;

const FUNCTION: &str = "functionDeclaration";
const PARAM: &str = "@param";
const DEPRECATED: &str = "@deprecated";
/// The order of the block tags: who wrote it, how it is built, what goes in, what comes out, what
/// else to read.
const TAG_ORDER: [&str; 13] = [
    "@author",
    "@version",
    "@constructor",
    "@receiver",
    PARAM,
    "@property",
    "@return",
    "@throws",
    "@exception",
    "@sample",
    "@see",
    "@since",
    "@suppress",
];

/// Each block tag that comes before a tag it should follow.
#[must_use]
pub fn kdoc_atclause_order(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for kdoc in KotlinDocs::new(root).kdocs() {
        let mut previous: Option<usize> = None;
        for tag in tags_of(kdoc) {
            let Some(index) = TAG_ORDER.iter().position(|name| *name == tag.name) else {
                continue;
            };
            if previous.is_some_and(|p| index < p) {
                matches.push(RuleMatch::at(tag.span, with_value(message, &tag.name)));
            }
            previous = Some(index);
        }
    }
    matches
}

/// Each `@deprecated` tag, which Kotlin replaces with the Deprecated annotation.
#[must_use]
pub fn kdoc_deprecated_tag(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    KotlinDocs::new(root)
        .kdocs()
        .into_iter()
        .flat_map(tags_of)
        .filter(|tag| tag.name == DEPRECATED)
        .map(|tag| RuleMatch::at(tag.span, message))
        .collect()
}

fn first_word(description: &str) -> &str {
    description.split_whitespace().next().unwrap_or("")
}

/// The names of the type parameters of a function.
fn type_parameter_names(function: &SyntaxNode) -> Vec<&str> {
    children_of(function, "typeParameters")
        .into_iter()
        .flat_map(|list| children_of(list, "typeParameter"))
        .filter_map(first_name)
        .map(text_of)
        .collect()
}

/// Each `@param` tag of a function whose parameters are not in the order of the tags, as the
/// declaration lists them. Tags of names the function does not declare are left to
/// `outdated-documentation`.
#[must_use]
pub fn kdoc_param_order(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in visits_of(root, FUNCTION) {
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        let parameters = parameter_names(visit.node);
        let mut previous: Option<usize> = None;
        for tag in tags_of(kdoc).into_iter().filter(|t| t.name == PARAM) {
            let name = first_word(&tag.description);
            let Some(index) = parameters.iter().position(|p| *p == name) else {
                continue;
            };
            if previous.is_some_and(|p| index < p) {
                matches.push(RuleMatch::at(tag.span, with_value(message, name)));
            }
            previous = Some(index);
        }
    }
    matches
}

/// Each `@param` tag of a function that names neither a parameter nor a type parameter of it.
#[must_use]
pub fn kdoc_outdated_param(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in visits_of(root, FUNCTION) {
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        let parameters = parameter_names(visit.node);
        let type_parameters = type_parameter_names(visit.node);
        for tag in tags_of(kdoc).into_iter().filter(|t| t.name == PARAM) {
            let name = first_word(&tag.description);
            if !name.is_empty() && !parameters.contains(&name) && !type_parameters.contains(&name) {
                matches.push(RuleMatch::at(tag.span, with_value(message, name)));
            }
        }
    }
    matches
}

fn kdoc_on_private(root: &SyntaxNode, kind: &str, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    visits_of(root, kind)
        .into_iter()
        .filter(|visit| !has_no_modifier(visit.node, &["private"]))
        .filter_map(|visit| docs.documenting(visit.node))
        .map(|kdoc| RuleMatch::at(kdoc.span, message))
        .collect()
}

/// Each KDoc comment of a private function.
#[must_use]
pub fn kdoc_on_private_function(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    kdoc_on_private(root, FUNCTION, message)
}

/// Each KDoc comment of a private property.
#[must_use]
pub fn kdoc_on_private_property(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    kdoc_on_private(root, "propertyDeclaration", message)
}
