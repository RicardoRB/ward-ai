//! The KDoc checks: misplaced comments, missing tags and undocumented declarations.
use super::super::support::{
    KotlinDocs, children_of, first_name, has_no_modifier, is_public, text_of,
};
use super::{visits_of, with_value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const FUNCTION: &str = "functionDeclaration";
const TYPES: [&str; 2] = ["classDeclaration", "objectDeclaration"];
const RETURN_TAG: &str = "@return";
const MEMBER_PARENTS: [&str; 2] = ["classMemberDeclaration", "topLevelObject"];
const TEST_SOURCE_SETS: [&str; 8] = [
    "test",
    "androidTest",
    "commonTest",
    "jvmTest",
    "androidUnitTest",
    "androidInstrumentedTest",
    "jsTest",
    "iosTest",
];

/// Each KDoc comment that is not followed by a declaration or a file header, as Checkstyle's
/// InvalidJavadocPosition reports Javadoc in such places.
#[must_use]
pub fn kdoc_position(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    docs.kdocs()
        .into_iter()
        .filter(|comment| !docs.precedes_declaration(comment))
        .map(|comment| RuleMatch::at(comment.span, message))
        .collect()
}

/// Each public class, interface or object that has no KDoc comment, as Checkstyle's
/// MissingJavadocType does for the public scope.
#[must_use]
pub fn missing_kdoc_type(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    visits(root, &|k| TYPES.contains(&k))
        .into_iter()
        .map(|visit| visit.node)
        .filter(|node| is_public(node) && docs.documenting(node).is_none())
        .map(|node| RuleMatch::at(node.span, message))
        .collect()
}

/// Each KDoc of a function that lacks an `@param` tag for a parameter, or an `@return` tag when the
/// function declares a result other than Unit, as Checkstyle's JavadocMethod checks the tags.
#[must_use]
pub fn kdoc_method(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in visits_of(root, FUNCTION) {
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        for tag in missing_tags(visit.node, text_of(kdoc)) {
            matches.push(RuleMatch::at(kdoc.span, with_value(message, &tag)));
        }
    }
    matches
}

fn missing_tags(function: &SyntaxNode, kdoc: &str) -> Vec<String> {
    let mut missing: Vec<String> = parameter_names(function)
        .into_iter()
        .filter(|name| !has_param_tag(kdoc, name))
        .map(|name| format!("@param {name}"))
        .collect();
    if returns_value(function) && !kdoc.contains(RETURN_TAG) {
        missing.push(RETURN_TAG.to_owned());
    }
    missing
}

/// Whether `kdoc` holds `@param`, whitespace and `name` that a word character does not continue,
/// as the pattern `@param\s+<name>\b` finds it.
fn has_param_tag(kdoc: &str, name: &str) -> bool {
    kdoc.match_indices(PARAM_TAG).any(|(at, _)| {
        let after = &kdoc[at + PARAM_TAG.len()..];
        let rest = after.trim_start_matches(|c: char| c.is_ascii_whitespace());
        rest.len() < after.len()
            && rest
                .strip_prefix(name)
                .is_some_and(|tail| !tail.starts_with(is_word) && ends_in_word(name))
    })
}

const PARAM_TAG: &str = "@param";

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn ends_in_word(name: &str) -> bool {
    name.chars().last().is_some_and(is_word)
}

pub(super) fn parameter_names(function: &SyntaxNode) -> Vec<&str> {
    children_of(function, "functionValueParameters")
        .into_iter()
        .flat_map(|list| children_of(list, "functionValueParameter"))
        .filter_map(first_name)
        .map(text_of)
        .collect()
}

fn returns_value(function: &SyntaxNode) -> bool {
    function.children.iter().any(|c| text_of(c) == ":")
        && children_of(function, "type")
            .into_iter()
            .any(|ty| text(ty) != "Unit")
}

/// Each public property that has no KDoc comment, outside the test source sets.
#[must_use]
pub fn undocumented_property(
    root: &SyntaxNode,
    unit: &SourceUnit,
    message: &str,
) -> Vec<RuleMatch> {
    undocumented(root, unit, message, "propertyDeclaration")
}

/// Each property of a class or a file that has no KDoc comment, whatever its visibility, unless
/// it overrides one; local properties are left alone.
#[must_use]
pub fn undocumented_member_property(root: &SyntaxNode, unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    if is_test_source(unit.path()) {
        return Vec::new();
    }
    let docs = KotlinDocs::new(root);
    visits_of(root, "propertyDeclaration")
        .into_iter()
        .filter(|visit| {
            visit.parent().is_some_and(|parent| MEMBER_PARENTS.contains(&parent.kind.as_str()))
                && has_no_modifier(visit.node, &["override"])
                && docs.documenting(visit.node).is_none()
        })
        .map(|visit| RuleMatch::at(visit.node.span, message))
        .collect()
}

/// Each public function that has no KDoc comment, outside the test source sets.
#[must_use]
pub fn undocumented_function(
    root: &SyntaxNode,
    unit: &SourceUnit,
    message: &str,
) -> Vec<RuleMatch> {
    undocumented(root, unit, message, FUNCTION)
}

/// Each public declaration of `kind` of a file or of a type that has no KDoc comment: a member or
/// top-level declaration that is not `override` and whose enclosing types are public too.
fn undocumented(root: &SyntaxNode, unit: &SourceUnit, message: &str, kind: &str) -> Vec<RuleMatch> {
    if is_test_source(unit.path()) {
        return Vec::new();
    }
    let docs = KotlinDocs::new(root);
    visits_of(root, kind)
        .into_iter()
        .filter(|visit| is_public_member(visit) && docs.documenting(visit.node).is_none())
        .map(|visit| RuleMatch::at(visit.node.span, message))
        .collect()
}

/// A source set directory sits right under `src`, as in `src/test/kotlin`.
fn is_test_source(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let segments: Vec<&str> = normalized.split('/').collect();
    segments
        .windows(2)
        .any(|pair| pair[0] == "src" && TEST_SOURCE_SETS.contains(&pair[1]))
}

fn is_public_member(visit: &Visit) -> bool {
    visit
        .parent()
        .is_some_and(|parent| MEMBER_PARENTS.contains(&parent.kind.as_str()))
        && is_public(visit.node)
        && has_no_modifier(visit.node, &["override"])
        && visit
        .ancestors
        .iter()
        .filter(|ancestor| TYPES.contains(&ancestor.kind.as_str()))
        .all(|ancestor| is_public(ancestor))
}
