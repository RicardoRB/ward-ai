//! The KDoc checks: misplaced comments, missing tags and undocumented declarations.
use crate::domain::checks::kotlin::source_tokens::{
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
        .filter(|visit| is_public(visit.node) && !is_local(visit) && encloses_public(visit))
        .map(|visit| visit.node)
        .filter(|node| docs.documenting(node).is_none())
        .map(|node| RuleMatch::at(node.span, message))
        .collect()
}

/// Each KDoc of a function that lacks an `@param` tag for a parameter, or an `@return` tag when the
/// function declares a result other than Unit, as Checkstyle's JavadocMethod checks the tags.
#[must_use]
pub fn kdoc_method(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    let has_own_nothing = declares_or_imports(root, "Nothing");
    for visit in visits_of(root, FUNCTION) {
        // An override has the contract of the function it overrides, documented there.
        if !has_no_modifier(visit.node, &["override"]) {
            continue;
        }
        let Some(kdoc) = docs.documenting(visit.node) else {
            continue;
        };
        for tag in missing_tags(visit.node, text_of(kdoc), has_own_nothing) {
            matches.push(RuleMatch::at(kdoc.span, with_value(message, &tag)));
        }
    }
    matches
}

fn missing_tags(function: &SyntaxNode, kdoc: &str, has_own_nothing: bool) -> Vec<String> {
    let mut missing: Vec<String> = parameter_names(function)
        .into_iter()
        .filter(|name| !has_param_tag(kdoc, name))
        .map(|name| format!("@param {name}"))
        .collect();
    if returns_value(function, has_own_nothing) && !kdoc.contains(RETURN_TAG) {
        missing.push(RETURN_TAG.to_owned());
    }
    missing
}

/// Whether `kdoc` documents the parameter `name`: `@param`, whitespace and the name, which a word
/// character does not continue, or the bracket form `@param[name]`, with or without a space.
fn has_param_tag(kdoc: &str, name: &str) -> bool {
    kdoc.match_indices(PARAM_TAG).any(|(at, _)| {
        let after = &kdoc[at + PARAM_TAG.len()..];
        let rest = after.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if let Some(bracketed) = rest.strip_prefix('[') {
            return bracketed.strip_prefix(name).is_some_and(|tail| tail.starts_with(']'));
        }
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

/// Whether the file declares a type called `name`, or imports another type under that name, so the
/// name is not the one of the standard library.
fn declares_or_imports(root: &SyntaxNode, name: &str) -> bool {
    let declared = ["classDeclaration", "objectDeclaration", "typeAlias"]
        .iter()
        .flat_map(|kind| visits_of(root, kind))
        .any(|visit| first_name(visit.node).is_some_and(|found| text_of(found) == name));
    let imported = visits_of(root, "importHeader").into_iter().any(|visit| {
        let written = text(visit.node);
        let written = written.trim().trim_end_matches(';');
        written.ends_with(&format!(".{name}")) && !written.ends_with(&format!("kotlin.{name}"))
            || written.ends_with(&format!("as{name}"))
    });
    declared || imported
}

fn returns_value(function: &SyntaxNode, has_own_nothing: bool) -> bool {
    function.children.iter().any(|c| text_of(c) == ":")
        && children_of(function, "type")
            .into_iter()
            // `Unit` has one value and `Nothing` none, so neither has a result to describe.
            .any(|ty| {
                let written = text(ty);
                let bottom = written == "kotlin.Nothing" || written == "Nothing" && !has_own_nothing;
                !bottom && written != "Unit" && written != "kotlin.Unit"
            })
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
                && has_no_modifier(visit.node, &["override", "actual"])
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

/// The kinds whose declarations nothing outside can name: bodies of functions, accessors,
/// initializers and lambdas, anonymous objects, and the bodies of enum entries.
const LOCAL_SCOPES: [&str; 9] = [
    "enumEntry",
    "functionBody",
    "block",
    "functionLiteral",
    "anonymousInitializer",
    "getter",
    "setter",
    "secondaryConstructor",
    "objectLiteral",
];

fn is_local(visit: &Visit) -> bool {
    visit
        .ancestors
        .iter()
        .any(|ancestor| LOCAL_SCOPES.contains(&ancestor.kind.as_str()))
}

/// Whether each type around the declaration is public.
fn encloses_public(visit: &Visit) -> bool {
    visit
        .ancestors
        .iter()
        .filter(|ancestor| TYPES.contains(&ancestor.kind.as_str()) || ancestor.kind == "companionObject")
        .all(|ancestor| is_public(ancestor))
}

/// Each public declaration of `kind` of a file or of a type that has no KDoc comment: a member or
/// top-level declaration that is not `override`, is not local and whose enclosing types are public
/// too.
fn undocumented(root: &SyntaxNode, unit: &SourceUnit, message: &str, kind: &str) -> Vec<RuleMatch> {
    if is_test_source(unit.path()) {
        return Vec::new();
    }
    let docs = KotlinDocs::new(root);
    visits_of(root, kind)
        .into_iter()
        .filter(|visit| {
            is_public_member(visit)
                // a test or benchmark is named for what it checks
                && has_no_modifier(visit.node, &["@Test", "@Benchmark"])
                && docs.documenting(visit.node).is_none()
        })
        .map(|visit| RuleMatch::at(visit.node.span, message))
        .collect()
}

/// A test source set: a directory named `test` or `<set>Test` (`commonTest`, `nativeTest`), as in
/// `src/test/kotlin`, `src/jvmTest/kotlin` and the module layout `jsTest/src/...`.
fn is_test_source(path: &str) -> bool {
    let normalized = path.replace('\\', "/");
    let mut segments: Vec<&str> = normalized.split('/').collect();
    segments.pop();
    segments.iter().any(|segment| {
        *segment == "test" || segment.strip_suffix("Test").is_some_and(|set| set.starts_with(|c: char| c.is_ascii_lowercase()))
    })
}

fn is_public_member(visit: &Visit) -> bool {
    visit
        .parent()
        .is_some_and(|parent| MEMBER_PARENTS.contains(&parent.kind.as_str()))
        && is_public(visit.node)
        && has_no_modifier(visit.node, &["override", "actual"])
        && !is_local(visit)
        && encloses_public(visit)
}

#[cfg(test)]
mod tests {
    use super::is_test_source;

    #[test]
    fn a_test_source_set_directory_is_recognised_wherever_it_sits() {
        for path in [
            "core/src/test/kotlin/A.kt",
            "mod/commonTest/src/kotlinx/A.kt",
            "mod/jsTest/src/A.kt",
            "okio/src/nativeTest/kotlin/A.kt",
            "guide/test/A.kt",
        ] {
            assert!(is_test_source(path), "{path}");
        }
    }

    #[test]
    fn main_sources_and_test_named_files_are_not_test_sources() {
        for path in ["core/src/commonMain/kotlin/A.kt", "src/main/kotlin/LatestTest.kt", "src/Test/kotlin/A.kt", "contest/src/A.kt"] {
            assert!(!is_test_source(path), "{path}");
        }
    }
}
