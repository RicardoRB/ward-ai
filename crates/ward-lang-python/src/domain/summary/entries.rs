//! The classes of a module and the instances its top level binds, as entries among the used names
//! of its summary, so that the project-wide join can tell what another file's name stands for.

use super::names::{Names, Typed, is_dotted};
use crate::domain::syntax::{children, identifier, text, tokens};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Marks, among the used names, a class the file declares and its bases.
const CLASS: &str = "class:";
/// Marks, among the used names, a name the module binds to an instance, and its type.
const INSTANCE: &str = "instance:";
/// The base of a class that no name spells, such as the result of a call.
const UNNAMED_BASE: &str = "?";
const PLAIN_METACLASSES: [&str; 2] = ["ABCMeta", "abc.ABCMeta"];

/// The `class:` entries of the module `tree` and one `instance:<name>=<type>` for every name of
/// `top_level` that has a known type.
pub(super) fn add(tree: &SyntaxNode, names: &Names<'_>, top_level: &[(String, Typed)], found: &mut BTreeSet<String>) {
    let instances = top_level.iter().filter_map(|(name, typed)| Some(format!("{INSTANCE}{name}={}", typed.as_ref()?)));
    found.extend(instances);
    Classes(names).collect(tree, found);
}

/// Reads class headers, resolving their bases through the imports of the module.
struct Classes<'n, 'o>(&'n Names<'o>);

impl Classes<'_, '_> {
    /// One `class:<name>=<bases>` entry for every class of the module, its bases resolved.
    fn collect(&self, node: &SyntaxNode, found: &mut BTreeSet<String>) {
        if node.kind == "classdef"
            && let Some(name) = children(node, "name").into_iter().next()
        {
            found.insert(format!("{CLASS}{}={}", identifier(name), self.bases(node).join(",")));
        }
        node.children.iter().for_each(|child| self.collect(child, found));
    }

    fn bases(&self, class: &SyntaxNode) -> Vec<String> {
        let header = &class.children[..class.children.len().saturating_sub(1)];
        let words: Vec<&str> = header.iter().flat_map(tokens).map(text).collect();
        let (Some(open), Some(close)) = (words.iter().position(|w| *w == "("), words.iter().rposition(|w| *w == ")")) else {
            return Vec::new();
        };
        arguments(&words[open + 1..close.max(open + 1)]).into_iter().filter_map(|argument| self.base(argument)).collect()
    }

    /// The class one argument of the class header derives from, if it makes it derive from one.
    fn base(&self, argument: &[&str]) -> Option<String> {
        if let [keyword, "=", value @ ..] = argument {
            let metaclass = *keyword == "metaclass" && !PLAIN_METACLASSES.contains(&self.0.resolve(&value.concat()).as_str());
            return metaclass.then(|| UNNAMED_BASE.to_owned());
        }
        let name = argument.iter().position(|w| *w == "[").map_or(argument, |at| &argument[..at]);
        Some(if is_dotted(name) { self.0.resolve(&name.concat()) } else { UNNAMED_BASE.to_owned() })
    }
}

/// The arguments of a header, split at the commas outside brackets.
pub(super) fn arguments<'w, 't>(words: &'w [&'t str]) -> Vec<&'w [&'t str]> {
    let mut depth = 0_usize;
    words
        .split(|word| {
            match *word {
                "(" | "[" => depth += 1,
                ")" | "]" => depth = depth.saturating_sub(1),
                _ => {}
            }
            *word == "," && depth == 0
        })
        .filter(|argument| !argument.is_empty())
        .collect()
}
