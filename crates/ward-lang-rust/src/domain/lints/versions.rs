//! The Rust version that the form a match advises needs, for the rules whose forms came in
//! different releases. A rule with one form states it as `min-target-version` of its row. The
//! finding is left out only where the package states a lower `rust-version`.
use super::structs;
use crate::domain::trees::{child, text as text_of};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

/// What the matched code `text` needs, numbered as `rust-version` is (1.63 is 163), or 0. The
/// text has no white space.
pub type Need = fn(text: &str, place: &Place) -> u32;

/// Where a match stands: the types the file declares and the nodes around it, the outermost first.
pub struct Place<'a> {
    declared: &'a BTreeSet<String>,
    around: Vec<&'a SyntaxNode>,
    results: &'a Results,
}

/// The names that each function writes as a `Result`, read once for a function however many matches
/// it holds.
#[derive(Default)]
struct Results(RefCell<HashMap<*const SyntaxNode, Rc<BTreeSet<String>>>>);

impl Results {
    fn of(&self, function: &SyntaxNode) -> Rc<BTreeSet<String>> {
        Rc::clone(self.0.borrow_mut().entry(std::ptr::from_ref(function)).or_insert_with(|| {
            let mut found = BTreeSet::new();
            written_results(function, &mut found);
            Rc::new(found)
        }))
    }
}

const RUST_1_13: u32 = 113;
const RUST_1_22: u32 = 122;
const RUST_1_41: u32 = 141;
const RUST_1_47: u32 = 147;
const RUST_1_52: u32 = 152;
const RUST_1_54: u32 = 154;
const RUST_1_62: u32 = 162;
const RUST_1_63: u32 = 163;
const RUST_1_70: u32 = 170;
const RUST_1_76: u32 = 176;
const RUST_1_82: u32 = 182;
const RUST_1_91: u32 = 191;

struct Needing {
    inner: Box<dyn RuleCheck>,
    need: Need,
}

/// The check `inner` with what `need` says of each match.
pub fn needing(inner: Box<dyn RuleCheck>, need: Need) -> Box<dyn RuleCheck> {
    Box::new(Needing { inner, need })
}

impl RuleCheck for Needing {
    fn node_kinds(&self) -> BTreeSet<String> {
        self.inner.node_kinds()
    }

    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        let found = self.inner.matches(root, unit);
        if found.is_empty() {
            return found;
        }
        // Where each code point starts, found once: a file may hold thousands of matches.
        let starts: Vec<usize> = unit.text().char_indices().map(|(at, _)| at).chain([unit.text().len()]).collect();
        let written = |span: Span| {
            let code = unit.text().get(*starts.get(span.start_offset())?..*starts.get(span.end_offset())?)?;
            Some(code.chars().filter(|one| !one.is_whitespace()).collect::<String>())
        };
        let declared = structs::declared_types(root);
        let results = Results::default();
        found
            .into_iter()
            .map(|one| {
                let place = Place { declared: &declared, around: one.span.map_or_else(Vec::new, |span| around(root, span)), results: &results };
                let needed = one.span.and_then(written).map_or(0, |code| (self.need)(&code, &place));
                one.with_target_needed(needed)
            })
            .collect()
    }
}

/// The nodes that hold `span`, from `root` down.
fn around(root: &SyntaxNode, span: Span) -> Vec<&SyntaxNode> {
    let holds = |node: &SyntaxNode| node.span.start_offset() <= span.start_offset() && span.end_offset() <= node.span.end_offset();
    let mut found = vec![root];
    let mut at = root;
    while let Some(inner) = at.children.iter().find(|c| !c.children.is_empty() && holds(c)) {
        found.push(inner);
        at = inner;
    }
    found
}

const fn when(holds: bool, version: u32) -> u32 {
    if holds { version } else { 0 }
}

/// `TAU` came in 1.47; `PI` and `E` are as old as the language.
pub fn tau_constant(text: &str, _: &Place) -> u32 {
    when(text.starts_with("6.28"), RUST_1_47)
}

/// `clone_into`, in place of an assigned `to_owned()`, came in 1.63; `clone_from` is older.
pub fn clone_into(text: &str, _: &Place) -> u32 {
    when(text.ends_with(".to_owned()"), RUST_1_63)
}

/// `?` came in 1.13 for a `Result` and in 1.22 for an `Option`.
pub fn question_mark_of_option(text: &str, _: &Place) -> u32 {
    if text.contains("=>returnNone") { RUST_1_22 } else { RUST_1_13 }
}

/// `bool::then_some`, in place of `then` with a constant, came in 1.62. `unwrap_or` and `ok_or`
/// are older.
pub fn then_some(text: &str, _: &Place) -> u32 {
    let last = |call: &str| text.rfind(call);
    when(last(".then(||") > last(".unwrap_or_else(||").max(last(".ok_or_else(||")), RUST_1_62)
}

/// `into_keys` and `into_values` came in 1.54; `keys` and `values` are older.
pub fn into_keys(text: &str, _: &Place) -> u32 {
    let last = |call: &str| text.rfind(call);
    when(last(".into_iter()") > last(".iter()").max(last(".iter_mut()")), RUST_1_54)
}

/// Before 1.41 a `From` for a type of another crate could not name a type parameter of the impl there, so only an
/// `Into` impl compiled when its target is such a type and names one. Without a parameter `From` always did.
pub fn from_of_foreign_type(text: &str, place: &Place) -> u32 {
    let header = text.split_once('{').map_or(text, |(header, _)| header);
    let Some((generics, rest)) = header.split_once("Into<") else { return 0 };
    let Some((target, _)) = rest.rsplit_once(">for") else { return 0 };
    let parameters = type_parameters(generics);
    let names_parameter = words(target).any(|word| parameters.contains(&word));
    let path = target.trim_start_matches('&');
    let own = ["crate::", "self::", "super::"].iter().any(|prefix| path.starts_with(prefix));
    let head = words(path).next().unwrap_or_default();
    when(names_parameter && !own && !place.declared.contains(head), RUST_1_41)
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|one: char| !(one.is_alphanumeric() || one == '_')).filter(|word| !word.is_empty())
}

/// The names of the type parameters in `impl<...>`, without lifetimes and constants.
fn type_parameters(header: &str) -> Vec<&str> {
    let Some((_, list)) = header.split_once("impl<") else { return Vec::new() };
    let (mut depth, mut start) = (0_i32, 0);
    let mut found = Vec::new();
    for (at, one) in list.char_indices().chain([(list.len(), ',')]) {
        match one {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth <= 0 => {
                found.push(list.get(start..at).unwrap_or_default());
                start = at + 1;
            }
            _ => {}
        }
        if depth < 0 {
            found.push(list.get(start..at).unwrap_or_default());
            break;
        }
    }
    found
        .into_iter()
        .filter(|parameter| !parameter.starts_with('\'') && !parameter.starts_with("const"))
        .filter_map(|parameter| words(parameter).next())
        .collect()
}

/// `is_some_and` and `is_ok_and` came in 1.70, `is_none_or` in 1.82.
pub fn map_or_predicate(text: &str, _: &Place) -> u32 {
    if text.rfind(".map_or(true,") > text.rfind(".map_or(false,") { RUST_1_82 } else { RUST_1_70 }
}

/// `Duration::from_mins` and `from_hours`, in place of `from_secs`, came in 1.91; the other units are old.
pub fn duration_unit(text: &str, _: &Place) -> u32 {
    when(text.contains("from_secs("), RUST_1_91)
}

/// `as_deref` came in 1.40 for an `Option` and 1.47 for a `Result`, which a written type shows.
pub fn as_deref_of_result(text: &str, place: &Place) -> u32 {
    let Some((receiver, _)) = text.split_once(".as_ref()") else { return 0 };
    let Some(function) = place.around.iter().rev().find(|node| node.kind == "function_") else { return 0 };
    when(place.results.of(function).contains(receiver), RUST_1_47)
}

/// The names of the parameters and `let`s under `node` that are written as a `Result`.
fn written_results(node: &SyntaxNode, found: &mut BTreeSet<String>) {
    let pattern = match node.kind.as_str() {
        "functionParamPattern" => child(node, "pattern"),
        "letStatement" => child(node, "patternNoTopAlt"),
        _ => None,
    };
    if let Some(pattern) = pattern
        && child(node, "type_").is_some_and(is_result)
    {
        found.insert(text_of(pattern));
    }
    node.children.iter().for_each(|c| written_results(c, found));
}

fn is_result(written: &SyntaxNode) -> bool {
    let written = text_of(written);
    let path = written.split('<').next().unwrap_or_default();
    path.rsplit("::").next().unwrap_or_default().trim_start_matches('&').trim_start_matches("mut") == "Result"
}

/// The calls of a chain that only an iterator has, or in the case of `filter` mostly one.
const ITERATOR_CALLS: [&str; 17] = [
    "iter", "iter_mut", "into_iter", "filter", "filter_map", "flat_map", "chars", "char_indices", "bytes", "lines",
    "split", "split_whitespace", "enumerate", "windows", "chunks", "values", "drain",
];

/// `inspect` of an `Option` or a `Result` came in 1.76; that of an iterator is as old as the language.
pub fn inspect_of_value(text: &str, place: &Place) -> u32 {
    let matched = place.around.iter().rev().find(|node| node.kind == "expression" && text_of(node) == text);
    let iterates = matched.is_some_and(|call| {
        child(call, "pathExprSegment").is_some_and(|method| text_of(method) == "map")
            && call.children.first().is_some_and(is_iterator)
    });
    if iterates { 0 } else { RUST_1_76 }
}

fn is_iterator(receiver: &SyntaxNode) -> bool {
    let called = child(receiver, "pathExprSegment").map(text_of);
    called.is_some_and(|name| ITERATOR_CALLS.contains(&name.as_str()))
        || receiver.kind == "rangeExpression"
        || receiver.children.iter().any(|c| matches!(c.kind.as_str(), "expression" | "rangeExpression" | "'..'") && is_iterator_inner(c))
}

fn is_iterator_inner(node: &SyntaxNode) -> bool {
    node.kind == "'..'" || node.kind != "closureExpression" && is_iterator(node)
}

/// `rem_euclid` came in 1.38 and could be called in a constant from 1.52.
pub fn rem_euclid_in_constant(_: &str, place: &Place) -> u32 {
    let constant = place.around.iter().rev().find_map(|node| match node.kind.as_str() {
        "constantItem" | "staticItem" | "constBlockExpression" => Some(true),
        "function_" => Some(child(node, "functionQualifiers").is_some_and(|q| child(q, "'const'").is_some())),
        "closureExpression" => Some(false),
        _ => None,
    });
    when(constant == Some(true), RUST_1_52)
}

#[cfg(test)]
mod tests {
    use super::Results;
    use std::rc::Rc;
    use ward_analysis_api::domain::ir::{Span, SyntaxNode};

    #[test]
    fn the_results_of_a_function_are_read_once_however_many_matches_it_holds() {
        let function = SyntaxNode::leaf("function_".to_owned(), Span::new(1, 1, 1, 1, 0, 1).expect("span"));
        let results = Results::default();
        assert!(Rc::ptr_eq(&results.of(&function), &results.of(&function)));
    }
}
