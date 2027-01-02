//! The KDoc checks that read the block tags of a comment: their order, the parameters they name,
//! and the tags that have a replacement. The tags come from the shared Javadoc tag reader, which
//! reads the same `@name description` rows in a KDoc comment.
use crate::domain::checks::javadoc::comment_tags::{Tag, tags_of};
use crate::domain::checks::kotlin::source_tokens::{KotlinDocs, children_of, first_name, has_no_modifier, text_of};
use super::docs::parameter_names;
use super::{visits_of, with_value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::rule::RuleMatch;

const FUNCTION: &str = "functionDeclaration";
const PARAM: &str = "@param";
const MEMBER_PARENTS: [&str; 2] = ["classMemberDeclaration", "topLevelObject"];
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
        for tag in kdoc_tags(kdoc) {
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
        .flat_map(kdoc_tags)
        .filter(|tag| tag.name == DEPRECATED)
        .map(|tag| RuleMatch::at(tag.span, message))
        .collect()
}

/// The block tags of a KDoc comment. A tag written with its name in brackets and no space, such as
/// `@param[name]`, is split into the tag and its description.
fn kdoc_tags(kdoc: &SyntaxNode) -> Vec<Tag> {
    let mut tags = tags_of(kdoc);
    for tag in &mut tags {
        if let Some(at) = tag.name.find('[') {
            let subject = tag.name.split_off(at);
            tag.description = format!("{subject} {}", tag.description).trim().to_owned();
        }
    }
    tags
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
        for tag in kdoc_tags(kdoc).into_iter().filter(|t| t.name == PARAM) {
            let name = param_name(&tag.description);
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
        for tag in kdoc_tags(kdoc).into_iter().filter(|t| t.name == PARAM) {
            let name = param_name(&tag.description);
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

/// The block tags KDoc defines; `@deprecated` is left to its own rule.
const KDOC_TAGS: [&str; 12] = [
    "@author",
    "@constructor",
    "@exception",
    "@param",
    "@property",
    "@receiver",
    "@return",
    "@sample",
    "@see",
    "@since",
    "@suppress",
    "@throws",
];
const NOT_ON_PROPERTY: [&str; 6] = ["@param", "@return", "@throws", "@exception", "@author", "@version"];
const NOT_ON_TYPE: [&str; 3] = ["@return", "@throws", "@exception"];
const TYPES: [&str; 2] = ["classDeclaration", "objectDeclaration"];

/// Each block tag that KDoc does not define, except `@deprecated`, in the KDoc of a declaration. A
/// KDoc before anything else documents nothing, so a build plugin may read its tags.
#[must_use]
pub fn kdoc_illegal_tag(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    docs.kdocs()
        .into_iter()
        .filter(|comment| docs.precedes_declaration(comment))
        .flat_map(kdoc_tags)
        .filter(|tag| tag.name != DEPRECATED && !KDOC_TAGS.contains(&tag.name.as_str()))
        .map(|tag| RuleMatch::at(tag.span, with_value(message, &tag.name)))
        .collect()
}

fn banned_tags(kdoc: &SyntaxNode, banned: &[&str], message: &str) -> Vec<RuleMatch> {
    kdoc_tags(kdoc)
        .into_iter()
        .filter(|tag| banned.contains(&tag.name.as_str()))
        .map(|tag| RuleMatch::at(tag.span, with_value(message, &tag.name)))
        .collect()
}

fn tags_not_on(root: &SyntaxNode, kinds: &[&str], banned: &[&str], message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in ward_analysis_engine::domain::check::visits(root, &|k| kinds.contains(&k)) {
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        matches.extend(banned_tags(kdoc, banned, message));
    }
    matches
}

/// Each block tag in the KDoc of a property that only a function can take. A variable declared in a
/// block of code is not a property.
#[must_use]
pub fn kdoc_tags_on_property(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    visits_of(root, "propertyDeclaration")
        .into_iter()
        .filter(|visit| visit.parent().is_some_and(|parent| MEMBER_PARENTS.contains(&parent.kind.as_str())))
        .filter_map(|visit| docs.documenting(visit.node))
        .flat_map(|kdoc| banned_tags(kdoc, &NOT_ON_PROPERTY, message))
        .collect()
}

/// Each block tag in the KDoc of a class or an object that only a function can take.
#[must_use]
pub fn kdoc_tags_on_type(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    tags_not_on(root, &TYPES, &NOT_ON_TYPE, message)
}

fn constructor_parameter_names(class: &SyntaxNode) -> Vec<&str> {
    children_of(class, "primaryConstructor")
        .into_iter()
        .flat_map(|constructor| children_of(constructor, "classParameters"))
        .flat_map(|list| children_of(list, "classParameter"))
        .filter_map(first_name)
        .map(text_of)
        .collect()
}

/// The name a `@param` tag gives: its first word, without the brackets of `@param [name]`.
fn param_name(description: &str) -> &str {
    first_word(description).trim_matches(|c| c == '[' || c == ']')
}

/// Each `@param` tag in the KDoc of a class that names neither a type parameter nor a parameter of
/// its primary constructor, and each type parameter the KDoc leaves without a tag.
#[must_use]
pub fn kdoc_type_param(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in visits_of(root, "classDeclaration") {
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        let type_parameters = type_parameter_names(visit.node);
        let declared = [type_parameters.clone(), constructor_parameter_names(visit.node)].concat();
        let tags: Vec<_> = kdoc_tags(kdoc).into_iter().filter(|t| t.name == PARAM).collect();
        for tag in &tags {
            let name = param_name(&tag.description);
            if !name.is_empty() && !declared.contains(&name) {
                matches.push(RuleMatch::at(tag.span, with_value(message, &format!("unknown tag for '{name}'"))));
            }
        }
        for name in type_parameters {
            if !tags.iter().any(|t| param_name(&t.description) == name) {
                matches.push(RuleMatch::at(kdoc.span, with_value(message, &format!("no tag for '{name}'"))));
            }
        }
    }
    matches
}

const THROWS: [&str; 2] = ["@throws", "@exception"];

/// Each KDoc comment whose closing delimiter has more than one asterisk, as `**/`.
#[must_use]
pub fn kdoc_end_delimiter(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    KotlinDocs::new(root)
        .kdocs()
        .into_iter()
        .filter(|kdoc| text_of(kdoc).ends_with("**/"))
        .map(|kdoc| RuleMatch::at(kdoc.span, message))
        .collect()
}

/// Each `@throws` or `@exception` tag whose type sorts before the one of the tag above it.
#[must_use]
pub fn kdoc_throws_order(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let mut matches = Vec::new();
    for kdoc in KotlinDocs::new(root).kdocs() {
        let mut previous = String::new();
        for tag in kdoc_tags(kdoc).into_iter().filter(|t| THROWS.contains(&t.name.as_str())) {
            let name = first_word(&tag.description);
            if name.is_empty() {
                continue;
            }
            if name.to_lowercase() < previous {
                matches.push(RuleMatch::at(tag.span, with_value(message, name)));
            }
            previous = name.to_lowercase();
        }
    }
    matches
}

/// Each `@throws` or `@exception` tag of a function that names an `Error` type the function does not
/// throw itself.
#[must_use]
pub fn kdoc_error_in_throws(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in visits_of(root, FUNCTION) {
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        let body = ward_analysis_engine::domain::check::text(visit.node);
        for tag in kdoc_tags(kdoc).into_iter().filter(|t| THROWS.contains(&t.name.as_str())) {
            let name = first_word(&tag.description);
            let simple = name.rsplit('.').next().unwrap_or(name);
            if simple.ends_with("Error") && !body.contains(&format!("throw{simple}(")) {
                matches.push(RuleMatch::at(tag.span, with_value(message, name)));
            }
        }
    }
    matches
}
