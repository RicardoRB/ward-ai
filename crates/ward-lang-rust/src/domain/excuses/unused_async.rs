//! An `async fn` that never awaits and yet has to be `async`: the file hands its result on as a future, passes it
//! as a function that returns one, or an attribute macro rewrites it.
use super::{Place, at_places, attributes, function_name, place, takes_self};
use crate::domain::trees::{leaves, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::UnitTypeFacts;

/// The attributes of the language itself, which leave the signature of a function as it is written.
const BUILT_IN: [&str; 20] = [
    "allow", "cfg", "cfg_attr", "cold", "deny", "deprecated", "doc", "expect", "export_name", "forbid", "inline",
    "link_section", "must_use", "no_mangle", "target_feature", "test", "track_caller", "warn", "ignore", "should_panic",
];

/// How a file uses a name other than by awaiting a call of it.
#[derive(Debug, Default, Clone, Copy)]
struct Uses {
    bare: bool,
    method: bool,
}

pub fn unused_async(root: &SyntaxNode, matched: &BTreeSet<Place>, _: &UnitTypeFacts) -> BTreeSet<Place> {
    let uses = uses(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        if node.kind == "function_" && (rewritten(node, above) || handed_on(node, &uses)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether an attribute that the language does not define, on the function or on its item, may need `async`.
fn rewritten(function: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
    std::iter::once(function)
        .chain(above.iter().rev().take(3).copied())
        .flat_map(attributes)
        .any(|attribute| !BUILT_IN.contains(&attribute.as_str()))
}

fn handed_on(function: &SyntaxNode, uses: &HashMap<String, Uses>) -> bool {
    let Some(found) = function_name(function).and_then(|name| uses.get(&name).copied()) else {
        return false;
    };
    found.bare || takes_self(function) && found.method
}

/// The names that the file calls without awaiting them or passes on as values: `bare` for a path (`name`,
/// `Type::name`), `method` for a call on a value. The tokens are read, so the arguments of a macro count too.
fn uses(root: &SyntaxNode) -> HashMap<String, Uses> {
    let mut all = Vec::new();
    leaves(root, &mut all);
    let tokens: Vec<String> = all.into_iter().map(text).collect();
    let closing = closing_parens(&tokens);
    let mut uses: HashMap<String, Uses> = HashMap::new();
    for (at, token) in tokens.iter().enumerate() {
        let before = at.checked_sub(1).map_or("", |i| tokens[i].as_str());
        if before == "fn" || !token.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            continue;
        }
        let after = after_turbofish(&tokens, at + 1);
        let next = tokens.get(after).map_or("", String::as_str);
        let unawaited = match next {
            "(" => closing.get(&after).is_some_and(|close| !awaited(&tokens, close + 1)),
            ")" | "," | ";" | "]" | "}" => {
                matches!(before, "(" | "," | "=" | "[" | "{" | "::" | "=>" | "&" | ":" | "return")
            }
            _ => false,
        };
        if unawaited {
            let found = uses.entry(token.clone()).or_default();
            found.method |= before == ".";
            found.bare |= before != ".";
        }
    }
    uses
}

fn awaited(tokens: &[String], at: usize) -> bool {
    tokens.get(at).is_some_and(|t| t == ".") && tokens.get(at + 1).is_some_and(|t| t == "await")
}

/// The index after `::<..>` when one starts at `at`, else `at`.
fn after_turbofish(tokens: &[String], at: usize) -> usize {
    if tokens.get(at).is_none_or(|t| t != "::") || tokens.get(at + 1).is_none_or(|t| t != "<") {
        return at;
    }
    let mut depth = 0_usize;
    for (index, token) in tokens.iter().enumerate().skip(at + 1) {
        depth += token.matches('<').count();
        depth = depth.saturating_sub(if token == "->" { 0 } else { token.matches('>').count() });
        if depth == 0 {
            return index + 1;
        }
    }
    at
}

fn closing_parens(tokens: &[String]) -> HashMap<usize, usize> {
    let mut open = Vec::new();
    let mut closing = HashMap::new();
    for (index, token) in tokens.iter().enumerate() {
        match token.as_str() {
            "(" => open.push(index),
            ")" => {
                if let Some(start) = open.pop() {
                    closing.insert(start, index);
                }
            }
            _ => {}
        }
    }
    closing
}
