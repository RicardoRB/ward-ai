//! Fixed membership tests, fixed lookups and the values a guard falls back to.

use super::super::syntax::{THREE_PARTS, is_identifier, is_token, leaves, text, words};
use super::facts::{FileFacts, is_no_return};
use super::literals::{is_constant, is_fixed};
use super::tokens::{self, Range};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const COMPARISONS: [&str; 4] = ["==", "!=", "<=", ">="];
const REQUEST_WORDS: [&str; 9] = [
    "request", "args", "form", "json", "GET", "POST", "environ", "argv", "headers",
];
const PUNCTUATION: [&str; 6] = ["[", "]", "(", ")", ",", "-"];

/// Whether `name` is assigned, bound by `as` or by `for` anywhere in `all`.
#[must_use]
pub fn assigns(all: &[String], name: &str) -> bool {
    (0..all.len()).any(|index| all[index] == name && assigned_at(all, index))
}

fn assigned_at(all: &[String], index: usize) -> bool {
    let before = if index > 0 {
        all[index - 1].as_str()
    } else {
        ""
    };
    let next = all.get(index + 1).map_or("", String::as_str);
    let assignment = next.ends_with('=') && !COMPARISONS.contains(&next);
    before != "." && (assignment || before == "as" || before == "for")
}

/// Whether the range is false when `name` is falsy: the name, or an `or` of such operands.
#[must_use]
pub fn falsy_implied_by(all: &[String], range: Range, name: &str) -> bool {
    let whole = tokens::unwrapped(all, range);
    if whole.to - whole.from == 1 {
        return all[whole.from] == name;
    }
    let operands = tokens::split(all, whole, "or");
    operands.len() > 1
        && operands
            .iter()
            .any(|operand| falsy_implied_by(all, *operand, name))
}

/// The name a `name in <fixed collection>` condition tells is in it, inside the branch; another
/// condition joined by `and` can only narrow the branch further.
#[must_use]
pub fn membership_inside(
    condition: &SyntaxNode,
    fixed: &HashSet<String>,
    bound: &HashSet<String>,
) -> Option<String> {
    let all = words(condition);
    let whole = Range::new(0, all.len());
    if tokens::has(&all, whole, "or") {
        return None;
    }
    tokens::split(&all, whole, "and")
        .into_iter()
        .find_map(|part| membership_test(&all[part.from..part.to], false, fixed, bound))
}

/// The name a `name not in <fixed collection>` branch that exits makes sure is in it, afterwards;
/// another condition joined by `or` has to be false too.
#[must_use]
pub fn membership_past(
    condition: &SyntaxNode,
    branch: &SyntaxNode,
    facts: &FileFacts,
    fixed: &HashSet<String>,
    bound: &HashSet<String>,
) -> Option<String> {
    if !exits(branch, facts) {
        return None;
    }
    let all = words(condition);
    let whole = Range::new(0, all.len());
    if tokens::has(&all, whole, "and") {
        return None;
    }
    tokens::split(&all, whole, "or")
        .into_iter()
        .find_map(|part| membership_test(&all[part.from..part.to], true, fixed, bound))
}

/// The name a `name not in <fixed collection>` branch that only falls back to a fixed value makes
/// sure is fixed, afterwards: it is in the collection, or the branch gave it the fixed value.
#[must_use]
pub fn membership_fallback(
    condition: &SyntaxNode,
    branch: &SyntaxNode,
    fixed: &HashSet<String>,
    bound: &HashSet<String>,
) -> Option<String> {
    let name = membership_test(&words(condition), true, fixed, bound)?;
    let statements = leaves(branch);
    (!statements.is_empty() && statements.iter().all(|leaf| sets_fixed(leaf, &name, bound))).then_some(name)
}

/// The name that a `<model>.__mapper__.has_property(name)` condition tells is a mapped property,
/// which no dunder or method of the model is, inside the branch.
#[must_use]
pub fn mapped_property_inside(condition: &SyntaxNode) -> Option<String> {
    let all = words(condition);
    if all.iter().any(|word| word == "not" || word == "or") {
        return None;
    }
    let call = all.len().checked_sub(4).filter(|&at| all[at] == "has_property" && all[at + 1] == "(")?;
    let name = &all[call + 2];
    (all[call + 3] == ")" && call > 0 && all[call - 1] == "." && is_identifier(name)).then(|| name.clone())
}

fn membership_test(
    all: &[String],
    negated: bool,
    fixed: &HashSet<String>,
    bound: &HashSet<String>,
) -> Option<String> {
    let operator = if negated { 3 } else { 2 };
    if all.len() <= operator
        || !is_identifier(&all[0])
        || all[0] == "not"
        || all[operator - 1] != "in"
        || negated != (all[1] == "not")
    {
        return None;
    }
    let collection = &all[operator..];
    let named = collection.len() == 1 && fixed.contains(&collection[0]);
    let called = collection.len() == 3
        && collection[1] == "("
        && collection[2] == ")"
        && fixed.contains(&format!("{}()", collection[0]));
    let configured = collection.len() > 1 && is_configured(collection, bound);
    (named || called || configured || is_fixed(collection)).then(|| all[0].clone())
}

/// A dotted name of the program's configuration, such as `settings.ALLOWED`, or one key of it
/// written with a literal, such as `app.config["ALLOWED"]`.
fn is_configured(collection: &[String], bound: &HashSet<String>) -> bool {
    let key = collection.iter().position(|token| token == "[");
    let end = key.unwrap_or(collection.len());
    let literal_key = key.is_none_or(|at| {
        collection.last().is_some_and(|last| last == "]")
            && collection.len() == at + 3
            && is_constant(&collection[at + 1])
    });
    literal_key && is_dotted_name(&collection[..end], bound) && collection[..end].len() > 1
}

/// Whether the branch ends by returning, raising or calling something that never returns.
#[must_use]
pub fn exits(branch: &SyntaxNode, facts: &FileFacts) -> bool {
    leaves(branch).last().is_some_and(|last| {
        last.kind == "return_stmt" || last.kind == "raise_stmt" || is_no_return(last, facts)
    })
}

/// The name a `name = fixed[...]` or `name = fixed.get(...)` statement reads from a fixed collection.
#[must_use]
pub fn fixed_lookup_target(statement: &SyntaxNode, fixed: &HashSet<String>) -> Option<String> {
    let parts = &statement.children;
    if statement.kind != "expr_stmt" || parts.len() != THREE_PARTS || !is_token(&parts[1], "=") {
        return None;
    }
    let target = words(&parts[0]);
    let value = words(&parts[2]);
    (target.len() == 1 && is_identifier(&target[0]) && is_lookup(&value, fixed))
        .then(|| target[0].clone())
}

fn is_lookup(value: &[String], fixed: &HashSet<String>) -> bool {
    if value.len() <= 3 || !fixed.contains(&value[0]) {
        return false;
    }
    let last = &value[value.len() - 1];
    if value[1] == "[" {
        return last == "]" && closes_at_end(value, 1, "[", "]");
    }
    value[1] == "."
        && value[2] == "get"
        && value[3] == "("
        && last == ")"
        && closes_at_end(value, 3, "(", ")")
        && !has_default(value)
}

fn has_default(value: &[String]) -> bool {
    let mut depth = 0;
    for token in &value[3..] {
        let single = token.chars().count() == 1;
        depth += i32::from(single && "([{".contains(token.as_str()));
        depth -= i32::from(single && ")]}".contains(token.as_str()));
        if depth == 1 && token == "," {
            return true;
        }
    }
    false
}

fn closes_at_end(value: &[String], open: usize, opener: &str, closer: &str) -> bool {
    let mut depth = 0;
    for (index, token) in value.iter().enumerate().skip(open) {
        depth += i32::from(token == opener);
        depth -= i32::from(token == closer);
        if depth == 0 {
            return index == value.len() - 1;
        }
    }
    false
}

/// Whether the leaf assigns `name` a fixed value.
#[must_use]
pub fn sets_fixed(leaf: &SyntaxNode, name: &str, bound: &HashSet<String>) -> bool {
    let parts = &leaf.children;
    leaf.kind == "expr_stmt"
        && parts.len() == THREE_PARTS
        && text(&parts[1]) == "="
        && words(&parts[0]) == [name]
        && fixed_value(&words(&parts[2]), bound)
}

/// Whether the tokens are a literal, or a dotted name, or a call of one with literal arguments.
#[must_use]
pub fn fixed_value(all: &[String], bound: &HashSet<String>) -> bool {
    if all.len() == 1 && is_constant(&all[0]) {
        return true;
    }
    let open = all.iter().position(|token| token == "(");
    let callee = open.map_or(all, |at| &all[..at]);
    is_dotted_name(callee, bound) && open.is_none_or(|at| is_literal_call(&all[at..]))
}

fn is_dotted_name(all: &[String], bound: &HashSet<String>) -> bool {
    if all.is_empty() || all.len().is_multiple_of(2) || bound.contains(&all[0]) {
        return false;
    }
    all.iter().enumerate().all(|(index, token)| {
        if index % 2 == 0 {
            is_identifier(token) && !REQUEST_WORDS.contains(&token.as_str())
        } else {
            token == "."
        }
    })
}

fn is_literal_call(all: &[String]) -> bool {
    let mut literal = false;
    for (index, token) in all.iter().enumerate() {
        if is_constant(token) {
            literal = true;
        } else if !is_filler(all, index) {
            return false;
        }
    }
    literal && all.last().is_some_and(|last| last == ")")
}

fn is_filler(all: &[String], index: usize) -> bool {
    let token = all[index].as_str();
    let keyword = all.get(index + 1).is_some_and(|next| next == "=") && is_identifier(token);
    PUNCTUATION.contains(&token) || token == "=" || keyword
}

/// The name a `name = <expr>.resolve()` or `name = os.path.realpath(...)` statement assigns, and
/// whether the value is a resolved path.
#[must_use]
pub fn path_assignment(statement: &SyntaxNode) -> Option<(String, bool)> {
    let parts = &statement.children;
    if statement.kind != "expr_stmt" || parts.len() != THREE_PARTS || !is_token(&parts[1], "=") {
        return None;
    }
    let target = words(&parts[0]);
    if target.len() != 1 || !is_identifier(&target[0]) {
        return None;
    }
    let value = words(&parts[2]);
    let realpath = ["os", ".", "path", ".", "realpath", "("];
    let resolve = value
        .iter()
        .rposition(|word| word == "resolve")
        .is_some_and(|at| {
            at > 0
                && value[at - 1] == "."
                && value.get(at + 1).is_some_and(|word| word == "(")
                && closes_at_end(&value, at + 1, "(", ")")
        });
    let resolved = resolve
        || (value.starts_with(&realpath.map(str::to_owned))
            && closes_at_end(&value, realpath.len() - 1, "(", ")"));
    Some((target[0].clone(), resolved))
}

/// The resolved names a `name.is_relative_to(base)` or `os.path.commonpath([...]) == base`
/// condition tells are inside the base folder, within the branch.
#[must_use]
pub fn contained_inside(condition: &SyntaxNode, resolved: &HashSet<String>) -> Vec<String> {
    let all = words(condition);
    let mut names = contained(&all, false, resolved);
    names.extend(contained_other(&all, false, resolved));
    names
}

/// The resolved names the negated condition makes sure are inside the base folder, past a branch
/// that exits.
#[must_use]
pub fn contained_past(
    condition: &SyntaxNode,
    branch: &SyntaxNode,
    facts: &FileFacts,
    resolved: &HashSet<String>,
) -> Vec<String> {
    if !exits(branch, facts) {
        return Vec::new();
    }
    let all = words(condition);
    let mut names = contained(&all, true, resolved);
    names.extend(contained_other(&all, true, resolved));
    names
}

/// The resolved names that `base in name.parents` or `str(name).startswith(base + os.sep)` tells
/// are inside a base folder (the negated forms hold past a branch that exits). A bare
/// `startswith(base)` is no proof: `/srv/tasks-other` starts with `/srv/tasks`.
fn contained_other(all: &[String], negated: bool, resolved: &HashSet<String>) -> Vec<String> {
    let all = match (all.first().map(String::as_str), negated) {
        (Some("not"), true) => &all[1..],
        (Some("not"), false) => return Vec::new(),
        (_, true) if !is_parents_test(all, true) => return Vec::new(),
        _ => all,
    };
    let names = if is_parents_test(all, negated) {
        vec![all[all.len() - 3].clone()]
    } else {
        separated_prefix(all).into_iter().collect()
    };
    names.into_iter().filter(|name| resolved.contains(name)).collect()
}

/// `<base> in name.parents`, or `<base> not in name.parents` when `negated`.
fn is_parents_test(all: &[String], negated: bool) -> bool {
    let operator = if negated { 2 } else { 1 };
    let Some(at) = all.len().checked_sub(3 + operator) else {
        return false;
    };
    let tail = &all[all.len() - 3..];
    let words_ok = if negated {
        all[at] == "not" && all[at + 1] == "in"
    } else {
        all[at] == "in"
    };
    at > 0
        && words_ok
        && is_identifier(&tail[0])
        && tail[1] == "."
        && tail[2] == "parents"
        && !all[..at].iter().any(|word| word == "and" || word == "or" || word == "not")
}

/// The name of `str(name).startswith(<base> + os.sep)` (or `name.startswith(...)`), when the
/// prefix ends with a path separator.
fn separated_prefix(all: &[String]) -> Option<String> {
    let (name, open) = if all.len() > 6 && all[0] == "str" && all[1] == "(" && all[3] == ")" {
        (all[2].clone(), 4)
    } else if all.len() > 3 {
        (all[0].clone(), 1)
    } else {
        return None;
    };
    let call = all.get(open..open + 3)?;
    let separated = ends_with_separator(all);
    (is_identifier(&name)
        && call == [".", "startswith", "("]
        && all.last().is_some_and(|last| last == ")")
        && closes_at_end(all, open + 2, "(", ")")
        && separated)
        .then_some(name)
}

fn ends_with_separator(all: &[String]) -> bool {
    let inner = &all[..all.len() - 1];
    let ends = |tail: &[&str]| inner.len() > tail.len() && inner[inner.len() - tail.len()..] == *tail;
    ends(&["+", "os", ".", "sep"]) || ends(&["+", "os", ".", "path", ".", "sep"]) || ends(&["+", "\"/\""]) || ends(&["+", "'/'"])
}

/// The resolved name that `try: name.relative_to(base)` proves is inside the base folder when
/// every handler of the `except` clauses exits.
#[must_use]
pub fn relative_to_try(
    body: &SyntaxNode,
    handlers: &[&SyntaxNode],
    facts: &FileFacts,
    resolved: &HashSet<String>,
) -> Option<String> {
    let statements = leaves(body);
    let [statement] = statements.as_slice() else {
        return None;
    };
    let all = words(statement);
    let shaped = all.len() > 5
        && is_identifier(&all[0])
        && all[1] == "."
        && all[2] == "relative_to"
        && all[3] == "("
        && closes_at_end(&all, 3, "(", ")");
    (shaped && resolved.contains(&all[0]) && !handlers.is_empty() && handlers.iter().all(|handler| exits(handler, facts)))
        .then(|| all[0].clone())
}

fn contained(all: &[String], negated: bool, resolved: &HashSet<String>) -> Vec<String> {
    let all = match (all.first().map(String::as_str), negated) {
        (Some("not"), true) => &all[1..],
        (Some("not"), false) => return Vec::new(),
        (_, true) if !is_commonpath(all) => return Vec::new(),
        _ => all,
    };
    let names = if is_commonpath(all) {
        let operator = if negated { "!=" } else { "==" };
        // `not commonpath(...) == base` is not handled: only the plain comparison is
        let close = all.iter().position(|word| word == ")");
        let compared = close.is_some_and(|at| all.get(at + 1).is_some_and(|op| op == operator));
        if compared {
            listed_names(all)
        } else {
            Vec::new()
        }
    } else if negated || all.get(1).is_some_and(|dot| dot == ".") {
        relative_name(all)
    } else {
        Vec::new()
    };
    names
        .into_iter()
        .filter(|name| resolved.contains(name))
        .collect()
}

fn relative_name(all: &[String]) -> Vec<String> {
    let shaped = all.len() > 5
        && is_identifier(&all[0])
        && all[1] == "."
        && all[2] == "is_relative_to"
        && all[3] == "("
        && closes_at_end(all, 3, "(", ")");
    if shaped {
        vec![all[0].clone()]
    } else {
        Vec::new()
    }
}

fn is_commonpath(all: &[String]) -> bool {
    let head = ["os", ".", "path", ".", "commonpath", "(", "["];
    all.len() > head.len() && all.iter().zip(head).all(|(word, want)| word == want)
}

/// The plain names of the list a `commonpath([...])` call reads.
fn listed_names(all: &[String]) -> Vec<String> {
    let Some(end) = all.iter().position(|word| word == "]") else {
        return Vec::new();
    };
    all[7..end]
        .split(|word| word == ",")
        .filter(|item| item.len() == 1 && is_identifier(&item[0]))
        .map(|item| item[0].clone())
        .collect()
}
