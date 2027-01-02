//! Javadoc checks that read a value a project configures (a tag, a pattern, a list of names) and
//! the checks on the order of the tags of one comment.
use crate::domain::checks::javadoc::comment_tags::COMMENT_OPENING;
use crate::domain::checks::modifiers::implied_modifiers::component_names;
use crate::domain::checks::javadoc::comment_tags::{
    MODIFIER_KINDS, Row, comment_text, documented_by, first_word, is_javadoc, kinds_of, methods,
    rows_of, tags_of,
};
use crate::domain::checks::javadoc::javadoc_regions::{Kind, blanked};
use crate::domain::checks::javadoc::javadoc_prose::documented_exception;
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::{Builtin, JavaRegex};

fn javadocs(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    all_descendants(root).into_iter().filter(|n| is_javadoc(n)).collect()
}

/// A block tag of the configured name whose text does not match the pattern.
pub fn illegal_block_tag(tag: &str, pattern: JavaRegex) -> FindBoxed {
    let wanted = if tag.starts_with('@') { tag.to_owned() } else { format!("@{tag}") };
    Box::new(move |root, _| {
        if wanted == "@" {
            return Vec::new();
        }
        javadocs(root)
            .into_iter()
            .flat_map(tags_of)
            .filter(|t| t.name == wanted && !pattern.is_match(&t.description))
            .map(|t| Hit::with(t.span, t.name))
            .collect()
    })
}

fn prose(comment: &SyntaxNode) -> String {
    rows_of(comment).iter().map(Row::content).collect::<Vec<_>>().join("\n")
}

fn without_markup(markup: &Builtin, written: &str) -> String {
    let cut = markup.find_all(written);
    written
        .chars()
        .enumerate()
        .filter(|(at, _)| !cut.iter().any(|&(from, to)| (from..to).contains(at)))
        .map(|(_, c)| c)
        .collect()
}

/// A Javadoc comment whose text matches the configured pattern; `ignore_markup` leaves out the HTML tags.
pub fn javadoc_regexp(pattern: JavaRegex, ignore_markup: bool) -> FindBoxed {
    let markup = Builtin::new("<[^>]*>");
    Box::new(move |root, _| {
        javadocs(root)
            .into_iter()
            .filter(|comment| {
                let written = prose(comment);
                let seen = if ignore_markup { without_markup(&markup, &written) } else { written };
                pattern.is_match(&seen)
            })
            .map(|comment| Hit::at(comment.span))
            .collect()
    })
}

/// A `@throws` tag of an error class, unless the method throws that error itself.
pub fn no_error_in_throws() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| methods(k)) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else { continue };
            let body = text(visit.node);
            for tag in tags_of(comment) {
                if !matches!(tag.name.as_str(), "@throws" | "@exception") {
                    continue;
                }
                let named = documented_exception(&tag.description);
                let written = first_word(&tag.description).trim_matches(|c: char| c == '}' || c == ',');
                let thrown = body.contains(&format!("thrownew{named}")) || body.contains(&format!("thrownew{written}"));
                if named.ends_with("Error") && !thrown {
                    hits.push(Hit::with(tag.span, named));
                }
            }
        }
        hits
    })
}

/// A `@throws` tag whose exception name sorts before the one of the tag above it.
pub fn throws_order() -> FindBoxed {
    Box::new(|root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| methods(k)) {
            let Some((_, comment)) = documented_by(&visit, &modifier_kinds) else { continue };
            let mut previous = String::new();
            for tag in tags_of(comment) {
                if !matches!(tag.name.as_str(), "@throws" | "@exception") {
                    continue;
                }
                let named = documented_exception(&tag.description).to_lowercase();
                if named.is_empty() {
                    continue;
                }
                if named < previous {
                    hits.push(Hit::with(tag.span, documented_exception(&tag.description)));
                }
                previous = named;
            }
        }
        hits
    })
}

/// How a `@see` reference ranks: a member of this type, then a member or a type by its simple name,
/// then a qualified name; among members a field, a constructor, a method; then fewer parameters first.
fn see_key(description: &str) -> Option<(u8, u8, usize)> {
    let target = match description.find('(') {
        Some(open) => description[..description[open..].find(')').map_or(description.len(), |c| open + c + 1)].trim(),
        None => first_word(description),
    };
    if target.is_empty() || target.starts_with('<') || target.starts_with('"') || target.contains("##") {
        return None;
    }
    let (owner, member) = target.split_once('#').map_or((target, None), |(o, m)| (o, Some(m)));
    let scope = if member.is_some() && owner.is_empty() { 0 } else if owner.contains('.') { 2 } else { 1 };
    let Some(member) = member else { return Some((scope, 0, 0)) };
    let name = member.split('(').next().unwrap_or_default();
    let kind = match (member.contains('('), name.chars().next().is_some_and(char::is_uppercase)) {
        (false, _) => 0,
        (true, true) => 1,
        (true, false) => 2,
    };
    let inside = member.split_once('(').map_or("", |(_, rest)| rest.trim_end_matches(')').trim());
    let parameters = if inside.is_empty() { 0 } else { inside.split(',').count() };
    Some((scope, kind, parameters))
}

/// A `@see` tag that ranks before the one above it.
pub fn see_tag_order() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            let mut previous = None;
            for tag in tags_of(comment).into_iter().filter(|t| t.name == "@see") {
                let Some(key) = see_key(&tag.description) else { continue };
                if previous.is_some_and(|p| key < p) {
                    hits.push(Hit::with(tag.span, first_word(&tag.description)));
                }
                previous = Some(key);
            }
        }
        hits
    })
}

/// A `{@link}` or `{@linkplain}` tag, with its reference.
static LINK: LazyLock<Builtin> = LazyLock::new(|| Builtin::new("\\{@link(?:plain)?\\s+([^\\s}]+)"));

/// The `{@link}` and `{@linkplain}` references of a comment, each with its place. A tag written
/// inside `{@code}`, `{@literal}` or `{@snippet}` is text and links nothing.
fn links(comment: &SyntaxNode) -> Vec<(ward_analysis_api::domain::ir::Span, String)> {
    let mut found = Vec::new();
    let written: Vec<char> = comment_text(comment).chars().collect();
    let shown: String = blanked(&written, &[Kind::Literal]).into_iter().collect();
    for (row, seen) in rows_of(comment).into_iter().zip(shown.split('\n')) {
        for caught in LINK.captures_all(seen) {
            if let Some((start, _)) = caught.range(1) {
                found.push((row.at(start, comment.span), caught.text(1).to_owned()));
            }
        }
    }
    found
}

/// Whether two written owners may name one type: they are equal, one is the simple name, or one
/// ends the other, as `Map.Entry` ends `java.util.Map.Entry`.
fn same_owner(one: &str, other: &str) -> bool {
    let ends = |long: &str, short: &str| {
        long.strip_suffix(short).is_some_and(|package| package.ends_with('.'))
    };
    one == other
        || !one.contains('.')
        || !other.contains('.')
        || ends(one, other)
        || ends(other, one)
}

/// A link to an API a comment already linked. Two different qualified names are two APIs, and a
/// simple name matches any owner that ends with it.
pub fn link_first_occurrence() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            let mut seen: Vec<(String, String)> = Vec::new();
            for (span, target) in links(comment) {
                let (owner, member) = target.split_once('#').unwrap_or((&target, ""));
                let simple = owner.rsplit('.').next().unwrap_or_default();
                let key = format!("{simple}#{member}");
                if seen.iter().any(|(k, o)| *k == key && same_owner(o, owner)) {
                    hits.push(Hit::with(span, target.clone()));
                }
                seen.push((key, owner.to_owned()));
            }
        }
        hits
    })
}

/// Whether `target` is written like a class: its last segment starts with an upper-case letter. A
/// package, such as `java.lang.ref`, is not one.
fn names_a_class(target: &str) -> bool {
    let simple = target.rsplit('.').next().unwrap_or_default();
    simple.starts_with(char::is_uppercase)
}

/// A link to a class of a well-known package, or to a well-known simple name; members are not reported.
pub fn link_well_known_api(packages: Vec<String>, names: Vec<String>) -> FindBoxed {
    Box::new(move |root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            for (span, target) in links(comment) {
                let known = match target.rsplit_once('.') {
                    Some((package, _)) => {
                        names_a_class(&target) && packages.iter().any(|p| p == package)
                    }
                    None => names.contains(&target),
                };
                if !target.contains('#') && known {
                    hits.push(Hit::with(span, target));
                }
            }
        }
        hits
    })
}

const TYPES: [&str; 5] = [
    "classDeclaration",
    "interfaceDeclaration",
    "enumDeclaration",
    "recordDeclaration",
    "annotationTypeDeclaration",
];

/// What the Javadoc of a type is checked for.
pub struct TypeDoc {
    /// Skip the check for the type parameters and record components.
    pub allow_missing_param_tags: bool,
    /// Annotation names that exempt a type.
    pub allowed_annotations: Vec<String>,
    /// What an `@author` tag must match, when set.
    pub author: Option<JavaRegex>,
    /// What a `@version` tag must match, when set.
    pub version: Option<JavaRegex>,
}

fn type_parameters(declaration: &SyntaxNode) -> Vec<String> {
    kid(declaration, "typeParameters")
        .map(|list| kids(list, "typeParameter").into_iter().filter_map(|p| kid(p, "identifier")).map(text).collect())
        .unwrap_or_default()
}

fn missing_param_tags(node: &SyntaxNode, described: &[String]) -> Vec<String> {
    let mut names: Vec<String> = type_parameters(node).into_iter().map(|n| format!("<{n}>")).collect();
    if node.kind == "recordDeclaration" {
        let mut components: Vec<String> = component_names(node).into_iter().collect();
        components.sort();
        names.extend(components);
    }
    names.retain(|n| !described.contains(n));
    names
}

fn format_problem(tags: &[super::comment_tags::Tag], name: &str, format: Option<&JavaRegex>) -> Option<String> {
    let format = format?;
    let found: Vec<_> = tags.iter().filter(|t| t.name == name).collect();
    if found.is_empty() {
        return Some(format!("has no {name} tag"));
    }
    found.iter().any(|t| !format.is_match(&t.description)).then(|| format!("has a {name} tag that does not match its format"))
}

/// The Javadoc of a type: a type parameter or record component with no `@param`, and an `@author`
/// or `@version` tag the project asks for.
pub fn javadoc_type(config: TypeDoc) -> FindBoxed {
    Box::new(move |root, _| {
        let modifier_kinds = kinds_of(&MODIFIER_KINDS);
        let mut hits = Vec::new();
        for visit in visits(root, &|k| TYPES.contains(&k)) {
            let Some((declaration, comment)) = documented_by(&visit, &modifier_kinds) else { continue };
            let written = declaration.modifiers(visit.node, &modifier_kinds);
            if config.allowed_annotations.iter().any(|a| written.iter().any(|w| w == a || w == &format!("@{a}"))) {
                continue;
            }
            let tags = tags_of(comment);
            let mut problems = Vec::new();
            if !config.allow_missing_param_tags {
                let described: Vec<String> =
                    tags.iter().filter(|t| t.name == "@param").map(|t| first_word(&t.description).to_owned()).collect();
                problems.extend(missing_param_tags(visit.node, &described).into_iter().map(|n| format!("has no @param tag for {n}")));
            }
            let inner = visit.ancestors.iter().any(|a| TYPES.contains(&a.kind.as_str()));
            if !inner {
                problems.extend(format_problem(&tags, "@author", config.author.as_ref()));
                problems.extend(format_problem(&tags, "@version", config.version.as_ref()));
            }
            hits.extend(problems.into_iter().map(|p| Hit::with(comment.span, p)));
        }
        hits
    })
}

/// A Javadoc comment that closes with more than one asterisk before the slash.
pub fn end_comment_delimiter() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        for comment in javadocs(root) {
            let Some(row) = rows_of(comment).pop() else { continue };
            let chars: Vec<char> = row.text.chars().collect();
            let written = row.text.trim_end();
            if !written.ends_with("*/") || written.trim_matches(|c| c == '/' || c == '*').is_empty() {
                continue;
            }
            let stars = chars.iter().rev().skip(1).take_while(|c| **c == '*').count();
            let first = chars.len() - 1 - stars;
            let opening = if row.index == 0 { COMMENT_OPENING.len() } else { 0 };
            if stars > 1 && first >= opening {
                hits.push(Hit::at(row.at(first, comment.span)));
            }
        }
        hits
    })
}
