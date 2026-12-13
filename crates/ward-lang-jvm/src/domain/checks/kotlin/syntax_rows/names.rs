//! The finders that read names, modifiers and imports.
use super::{Options, child, has_modifier, has_token};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

/// The modifier keywords of the Kotlin coding conventions, with the position of each in the
/// recommended order.
const ORDER: [(&str, usize); 27] = [
    ("public", 1),
    ("protected", 1),
    ("private", 1),
    ("internal", 1),
    ("expect", 2),
    ("actual", 2),
    ("final", 3),
    ("open", 3),
    ("abstract", 3),
    ("sealed", 3),
    ("const", 3),
    ("external", 4),
    ("override", 5),
    ("lateinit", 6),
    ("tailrec", 7),
    ("vararg", 8),
    ("suspend", 9),
    ("inner", 10),
    ("enum", 11),
    ("annotation", 11),
    ("companion", 12),
    ("inline", 13),
    ("value", 13),
    ("infix", 14),
    ("operator", 15),
    ("data", 16),
    ("fun", 11),
];

fn rank(word: &str) -> Option<usize> {
    ORDER.iter().find(|(name, _)| *name == word).map(|(_, rank)| *rank)
}

/// A modifier list whose keywords are not in the order of the coding conventions.
#[must_use]
pub fn modifier_order(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let lists = |kind: &str| kind == "modifierList" || kind == "functionModifierList";
    visits(root, &lists)
        .into_iter()
        .map(|visit| visit.node)
        .filter_map(|list| {
            let words: Vec<_> = list
                .children
                .iter()
                .filter(|c| c.kind == "modifier")
                .flat_map(|modifier| leaves(modifier))
                .filter_map(|leaf| rank(leaf_text(leaf)).map(|rank| (rank, leaf_text(leaf))))
                .collect();
            let late = words.windows(2).find(|pair| pair[0].0 > pair[1].0)?;
            Some(RuleMatch::at(list.span, options.say(late[1].1)))
        })
        .collect()
}

/// A parameter of a function that overrides nothing whose name does not match the pattern.
#[must_use]
pub fn parameter_name(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let Some(pattern) = options.pattern.as_ref() else { return Vec::new() };
    visits(root, &|kind| kind == "functionDeclaration")
        .into_iter()
        .map(|visit| visit.node)
        .filter(|function| !has_modifier(function, "override"))
        .filter_map(|function| child(function, "functionValueParameters"))
        .flat_map(|list| list.children.iter())
        .filter(|c| c.kind == "functionValueParameter")
        .filter_map(|parameter| child(child(parameter, "parameter")?, "simpleIdentifier"))
        .filter(|name| !pattern.is_whole_match(&text(name)))
        .map(|name| RuleMatch::at(name.span, options.say(&text(name))))
        .collect()
}

/// A declared name with a run of capital letters longer than the limit, as `parseXMLDocument`
/// with a limit of two. A name written only in capitals, as a constant, is not reported.
#[must_use]
pub fn abbreviation_as_word_in_name(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let declared = |kind: &str| {
        matches!(
            kind,
            "classDeclaration" | "objectDeclaration" | "functionDeclaration" | "propertyDeclaration" | "parameter" | "classParameter"
        )
    };
    visits(root, &declared)
        .into_iter()
        .filter(|visit| !has_modifier(visit.node, "override") && !super::super::declarations::names::has_fixed_name(visit.node, &visit.ancestors))
        .map(|visit| visit.node)
        .filter_map(declared_name)
        .filter(|name| too_long_abbreviation(&text(name), options.max))
        .map(|name| RuleMatch::at(name.span, options.say(&text(name))))
        .collect()
}

fn declared_name(node: &SyntaxNode) -> Option<&SyntaxNode> {
    match node.kind.as_str() {
        "functionDeclaration" => child(node, "identifier"),
        "propertyDeclaration" => child(child(node, "variableDeclaration")?, "simpleIdentifier"),
        _ => child(node, "simpleIdentifier"),
    }
}

fn too_long_abbreviation(name: &str, allowed: usize) -> bool {
    let letters: Vec<char> = name.chars().collect();
    if letters.first() == Some(&'`') || letters.iter().all(|c| c.is_uppercase() || c.is_ascii_digit() || *c == '_') {
        return false;
    }
    let mut start = 0;
    while start < letters.len() {
        if !letters[start].is_uppercase() {
            start += 1;
            continue;
        }
        let end = letters[start..].iter().position(|c| !c.is_uppercase()).map_or(letters.len(), |n| start + n);
        let next_is_word = letters.get(end).is_some_and(|c| c.is_lowercase());
        let length = if next_is_word { end - start - 1 } else { end - start };
        if length > allowed {
            return true;
        }
        start = end;
    }
    false
}

/// An import written twice, or one from the package of the file.
#[must_use]
pub fn redundant_import(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let package = visits(root, &|kind| kind == "packageHeader")
        .first()
        .and_then(|visit| child(visit.node, "identifier").map(text))
        .unwrap_or_default();
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "importHeader") {
        let import = visit.node;
        let written = text(import);
        let name = child(import, "identifier").map(text).unwrap_or_default();
        let own_package = !has_token(import, "*") && child(import, "importAlias").is_none() && name.rsplit_once('.').is_some_and(|(qualifier, _)| qualifier == package);
        if !seen.insert(written) || own_package {
            found.push(RuleMatch::at(import.span, options.say(&name)));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::too_long_abbreviation;

    #[test]
    fn a_run_of_capitals_is_measured_without_the_capital_that_starts_the_next_word() {
        assert!(!too_long_abbreviation("parseXMLDocument", 3));
        assert!(too_long_abbreviation("parseXMLHTTPDocument", 3));
        assert!(too_long_abbreviation("readHTTPS", 3));
        assert!(!too_long_abbreviation("MAX_RETRY_COUNT", 3));
        assert!(!too_long_abbreviation("getUrl", 0));
        assert!(too_long_abbreviation("getURL", 0));
    }
}
