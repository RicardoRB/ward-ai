//! An `async fn` that never awaits and yet has to be `async`: the file hands its result on as a future, passes it
//! as a function that returns one, or an attribute macro rewrites it.
use super::declared::{Declared, Names, head};
use super::{ITEM_DEPTH, Place, at_places, attributes, function_name, place, takes_self};
use crate::domain::trees::{all, child, children, leaves, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The attributes of the language itself, which leave the signature of a function as it is written.
const BUILT_IN: [&str; 20] = [
    "allow", "cfg", "cfg_attr", "cold", "deny", "deprecated", "doc", "expect", "export_name", "forbid", "inline",
    "link_section", "must_use", "no_mangle", "target_feature", "test", "track_caller", "warn", "ignore", "should_panic",
];

/// How a file uses a name other than by awaiting a call of it. A method call keeps the type of its receiver, where
/// the source states it, and how many arguments it passes.
#[derive(Debug, Default)]
struct Uses {
    bare: bool,
    method: Vec<(Option<String>, usize)>,
}

pub fn unused_async(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let uses = uses(root);
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        if node.kind == "function_" && (rewritten(node, above) || handed_on(node, above, &uses)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// Whether an attribute that the language does not define, on the function or on its item, may need `async`.
fn rewritten(function: &SyntaxNode, above: &[&SyntaxNode]) -> bool {
    std::iter::once(function)
        .chain(above.iter().rev().take(ITEM_DEPTH).copied())
        .flat_map(attributes)
        .any(|attribute| !BUILT_IN.contains(&attribute.as_str()))
}

fn handed_on(function: &SyntaxNode, above: &[&SyntaxNode], uses: &HashMap<String, Uses>) -> bool {
    let Some(found) = function_name(function).and_then(|name| uses.get(&name)) else {
        return false;
    };
    let block = above.iter().rev().find(|one| matches!(one.kind.as_str(), "inherentImpl" | "traitImpl"));
    let own = block.and_then(|one| child(one, "type_")).map(text);
    let parameters = child(function, "functionParameters")
        .map_or(0, |all_of| children(all_of, "functionParam").count());
    let calls_it = |(of, passed): &(Option<String>, usize)| {
        let other = of.as_deref().zip(own.as_deref()).is_some_and(|(of, own)| head(of) != head(own) && head(of) != "Self");
        *passed == parameters && !other
    };
    found.bare || takes_self(function) && found.method.iter().any(calls_it)
}

/// A function of the file, with the names it binds.
struct Scope {
    start: usize,
    end: usize,
    locals: Names,
}

/// The names that the file calls without awaiting them or passes on as values: `bare` for a path (`name`,
/// `Type::name`), `method` for a call on a value. The tokens are read, so the arguments of a macro count too. A name
/// that its function binds is that local, and a `use` only imports.
fn uses(root: &SyntaxNode) -> HashMap<String, Uses> {
    let mut all_leaves = Vec::new();
    leaves(root, &mut all_leaves);
    let placed: Vec<(usize, String)> =
        all_leaves.into_iter().map(|leaf| (leaf.span.start_offset(), text(leaf))).collect();
    let imports: Vec<Place> = all(root, "useDeclaration").into_iter().map(place).collect();
    let declared = Declared::of(root);
    let scopes: Vec<Scope> = functions(root)
        .into_iter()
        .map(|function| {
            let mut locals = Names::new();
            declared.bind(function, &mut locals);
            Scope { start: function.span.start_offset(), end: function.span.end_offset(), locals }
        })
        .collect();
    let tokens: Vec<String> = placed.iter().map(|(_, one)| one.clone()).collect();
    let closing = closing_parens(&tokens);
    let mut uses: HashMap<String, Uses> = HashMap::new();
    let (mut open, mut next_scope): (Vec<&Scope>, usize) = (Vec::new(), 0);
    for (at, (offset, token)) in placed.iter().enumerate() {
        while scopes.get(next_scope).is_some_and(|one| one.start <= *offset) {
            open.push(&scopes[next_scope]);
            next_scope += 1;
        }
        while open.last().is_some_and(|one| one.end <= *offset) {
            open.pop();
        }
        let before = at.checked_sub(1).map_or("", |i| tokens[i].as_str());
        let imported = imports.partition_point(|(start, _)| start <= offset);
        if before == "fn"
            || imported.checked_sub(1).is_some_and(|i| *offset < imports[i].1)
            || !token.starts_with(|c: char| c.is_alphabetic() || c == '_')
        {
            continue;
        }
        let after = after_turbofish(&tokens, at + 1);
        let next = tokens.get(after).map_or("", String::as_str);
        let local = before != "." && before != "::" && open.last().is_some_and(|one| one.locals.contains_key(token));
        let unawaited = match next {
            "(" => closing.get(&after).is_some_and(|close| !awaited(&tokens, close + 1)),
            ")" | "," | ";" | "]" | "}" => {
                matches!(before, "(" | "," | "=" | "[" | "{" | "::" | "=>" | "&" | ":" | "return")
            }
            _ => false,
        };
        if unawaited && !local {
            let found = uses.entry(token.clone()).or_default();
            if before == "." {
                let receiver = at.checked_sub(2).map_or("", |i| tokens[i].as_str());
                let of = open.last().and_then(|one| one.locals.get(receiver).cloned().flatten());
                found.method.push((of, arguments(&tokens, after, &closing)));
            } else {
                found.bare = true;
            }
        }
    }
    uses
}

/// The functions below `node`, in source order.
fn functions(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    let mut left = vec![node];
    while let Some(one) = left.pop() {
        if one.kind == "function_" {
            found.push(one);
        }
        left.extend(one.children.iter().rev());
    }
    found
}

/// How many arguments the call whose `(` is at `open` passes.
fn arguments(tokens: &[String], open: usize, closing: &HashMap<usize, usize>) -> usize {
    let Some(&close) = closing.get(&open) else { return 0 };
    let mut depth = 0_usize;
    let mut commas = 0;
    for token in &tokens[open + 1..close] {
        match token.as_str() {
            "(" | "[" | "{" | "<" => depth += 1,
            ")" | "]" | "}" | ">" => depth = depth.saturating_sub(1),
            "," if depth == 0 => commas += 1,
            _ => {}
        }
    }
    let trailing = tokens[close - 1] == ",";
    if close == open + 1 { 0 } else { commas + usize::from(!trailing) }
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
