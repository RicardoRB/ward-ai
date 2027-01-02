//! The KDoc checks that read the prose of a comment: the end of its first sentence and the
//! properties its text names between square brackets.
use crate::domain::checks::kotlin::source_tokens::{KotlinDocs, first_name, has_no_modifier, is_kdoc, is_public, text_of};
use super::{visits_of, with_value};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{COMMENT_KIND, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The lines of a KDoc comment without the delimiters and the leading asterisks.
fn body_lines(kdoc: &SyntaxNode) -> Vec<String> {
    let raw = text_of(kdoc);
    let inner = raw.strip_prefix("/**").unwrap_or(raw);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    inner
        .lines()
        .map(|line| line.trim().trim_start_matches('*').trim().to_owned())
        .collect()
}

/// The paragraph that opens the description: the lines up to a blank line or a block tag.
fn first_paragraph(lines: &[String]) -> String {
    let start = lines.iter().position(|line| !line.is_empty()).unwrap_or(lines.len());
    let rest = &lines[start..];
    let end = rest.iter().position(|line| line.is_empty() || line.starts_with('@')).unwrap_or(rest.len());
    rest[..end].join("\n")
}

/// Whether `paragraph` ends a sentence: a full stop, question or exclamation mark followed by a
/// space, a line break or a tag, or a closing mark or colon at the very end.
fn ends_a_sentence(paragraph: &str) -> bool {
    let chars: Vec<char> = paragraph.chars().collect();
    chars.iter().enumerate().any(|(at, c)| match (c, chars.get(at + 1)) {
        ('.' | '?' | '!', Some(next)) => next.is_whitespace() || *next == '<',
        ('.' | '?' | '!' | ':', None) => true,
        _ => false,
    })
}

/// Each KDoc comment whose first sentence never ends in a full stop, question mark or exclamation
/// mark. A `/** */` inside a function body documents nothing (it may hold a data dump), so it is
/// left to the `kdoc` rule.
#[must_use]
pub fn kdoc_end_of_sentence(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == COMMENT_KIND)
        .into_iter()
        .filter(|visit| is_kdoc(visit.node) && visit.ancestors.iter().all(|a| a.kind != "functionBody"))
        .map(|visit| visit.node)
        .filter(|kdoc| {
            let paragraph = first_paragraph(&body_lines(kdoc));
            !paragraph.is_empty() && !ends_a_sentence(&paragraph)
        })
        .map(|kdoc| RuleMatch::at(kdoc.span, message))
        .collect()
}

/// The names between square brackets in `lines`, in order, once each.
fn bracketed_names(lines: &[String]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for line in lines {
        let mut rest = line.as_str();
        while let Some(open) = rest.find('[') {
            let Some(close) = rest[open..].find(']') else { break };
            let name = &rest[open + 1..open + close];
            let plain = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
            if plain && !names.iter().any(|seen| seen == name) {
                names.push(name.to_owned());
            }
            rest = &rest[open + close + 1..];
        }
    }
    names
}

/// The names of the properties declared directly in the body of `class` that are `private`.
fn private_property_names<'a>(root: &'a SyntaxNode, class: &SyntaxNode) -> Vec<&'a str> {
    visits_of(root, "propertyDeclaration")
        .into_iter()
        .filter(|visit| {
            let owner = visit.ancestors.iter().rev().find(|a| a.kind == "classDeclaration");
            owner.is_some_and(|a| a.span.start_offset() == class.span.start_offset())
                && !has_no_modifier(visit.node, &["private"])
        })
        .filter_map(|visit| first_name(visit.node).map(text_of))
        .collect()
}

/// The kinds that declare a type, whose members are their own. A companion object is not one of them:
/// the class names its members without a qualifier.
const OWNERS: [&str; 3] = ["classDeclaration", "objectDeclaration", "objectLiteral"];

/// The names of the public functions, classes and objects that are members of `class`.
fn public_member_names<'a>(root: &'a SyntaxNode, class: &SyntaxNode) -> Vec<&'a str> {
    ["functionDeclaration", "classDeclaration", "objectDeclaration"]
        .iter()
        .flat_map(|kind| visits_of(root, kind))
        .filter(|visit| {
            let owner = visit.ancestors.iter().rev().find(|a| OWNERS.contains(&a.kind.as_str()) || a.kind == "functionBody");
            owner.is_some_and(|a| a.kind == "classDeclaration" && a.span.start_offset() == class.span.start_offset())
                && is_public(visit.node)
        })
        .filter_map(|visit| first_name(visit.node).map(text_of))
        .collect()
}

/// Each reference in the KDoc of a class to a private property of that class, as `[name]`. A name that
/// a public member has too may mean that member, so it is not reported.
#[must_use]
pub fn kdoc_references_private_property(root: &SyntaxNode, _unit: &SourceUnit, message: &str) -> Vec<RuleMatch> {
    let docs = KotlinDocs::new(root);
    let mut matches = Vec::new();
    for visit in visits_of(root, "classDeclaration") {
        let Some(kdoc) = docs.documenting(visit.node) else { continue };
        let private = private_property_names(root, visit.node);
        let public = public_member_names(root, visit.node);
        for name in bracketed_names(&body_lines(kdoc)) {
            if private.contains(&name.as_str()) && !public.contains(&name.as_str()) {
                matches.push(RuleMatch::at(kdoc.span, with_value(message, &name)));
            }
        }
    }
    matches
}
