//! Bindings of one function whose names differ by a single character, which are easy to mistake for each other. The
//! names a function binds are its parameters, its `let` patterns and its `match` arm patterns, kept for the block
//! that holds them.
use super::Found;
use crate::domain::test_code;
use crate::domain::trees::{child, children, text};
use std::cmp::Ordering;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The shortest name that is compared; two names of this length are too short to be confused.
const MIN_NAME_LENGTH: usize = 3;

/// Names that read apart although they are one letter away from each other; a name that starts or ends with one of
/// a group is not compared with the others of the group.
const ALLOWED_TO_BE_SIMILAR: [&[&str]; 9] = [
    &["parsed", "parser"],
    &["lhs", "rhs"],
    &["tx", "rx"],
    &["set", "get"],
    &["args", "arms"],
    &["qpath", "path"],
    &["lit", "lint"],
    &["wparam", "lparam"],
    &["iter", "item"],
];

/// Letters that look alike on screen.
const LOOK_ALIKE: [(char, char); 4] = [('l', 'i'), ('l', '1'), ('i', '1'), ('u', 'v')];

/// A binding that an earlier one of the function may be mistaken for.
struct Known {
    name: String,
    length: usize,
    group: &'static [&'static str],
}

/// A binding whose name is one letter away from the name of another binding of the function.
pub(crate) fn similar_names(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, false, &mut found);
    found
}

fn visit(node: &SyntaxNode, test: bool, found: &mut Vec<Found>) {
    let test = test || test_code::is_test_item(node);
    if node.kind == "function_" && !test {
        check_function(node, found);
    }
    node.children.iter().for_each(|c| visit(c, test && node.kind != "crate", found));
}

fn check_function(function: &SyntaxNode, found: &mut Vec<Found>) {
    let mut known = Vec::new();
    let params = child(function, "functionParameters").into_iter().flat_map(|p| children(p, "functionParam"));
    for pattern in params.filter_map(|p| child(p, "functionParamPattern")).filter_map(|p| child(p, "pattern")) {
        bind(pattern, &mut known, found);
    }
    if let Some(body) = child(function, "blockExpression") {
        walk(body, &mut known, found);
    }
}

/// Binds the names of the patterns below `node` in source order. A block and a match arm keep their names to
/// themselves; a nested function has names of its own.
fn walk(node: &SyntaxNode, known: &mut Vec<Known>, found: &mut Vec<Found>) {
    let kept = known.len();
    match node.kind.as_str() {
        "function_" => {}
        "letStatement" => let_statement(node, known, found),
        "matchArm" => {
            if let Some(pattern) = child(node, "pattern") {
                bind(pattern, known, found);
            }
            let rest = node.children.iter().filter(|c| c.kind != "pattern");
            rest.for_each(|c| walk(c, known, found));
            known.truncate(kept);
        }
        _ => {
            node.children.iter().for_each(|c| walk(c, known, found));
            if node.kind == "blockExpression" {
                known.truncate(kept);
            }
        }
    }
}

/// The initializer is read before the pattern binds, and the names it binds inside blocks are gone after it.
fn let_statement(node: &SyntaxNode, known: &mut Vec<Known>, found: &mut Vec<Found>) {
    let kept = known.len();
    let pattern = child(node, "patternNoTopAlt");
    for part in node.children.iter().filter(|c| matches!(c.kind.as_str(), "expression" | "blockExpression")) {
        walk(part, known, found);
    }
    known.truncate(kept);
    if let Some(pattern) = pattern {
        bind(pattern, known, found);
    }
}

/// Checks and records each name a pattern binds; of alternatives `a | b` the first stands for all.
fn bind(pattern: &SyntaxNode, known: &mut Vec<Known>, found: &mut Vec<Found>) {
    if pattern.kind == "identifierPattern" {
        if let Some(identifier) = child(pattern, "identifier") {
            record(identifier, known, found);
        }
        return;
    }
    let alternatives = if pattern.kind == "pattern" { 1 } else { usize::MAX };
    let mut seen = 0;
    for part in &pattern.children {
        if part.kind == "patternNoTopAlt" {
            seen += 1;
        }
        if seen <= alternatives {
            bind(part, known, found);
        }
    }
}

fn record(identifier: &SyntaxNode, known: &mut Vec<Known>, found: &mut Vec<Found>) {
    let name = text(identifier);
    let length = name.chars().count();
    if length < MIN_NAME_LENGTH || name.starts_with('_') || name.chars().any(char::is_uppercase) {
        return;
    }
    if known.iter().any(|earlier| confusable(&name, length, earlier)) {
        found.push(Found::sure(identifier.span));
    } else {
        let group = ALLOWED_TO_BE_SIMILAR.iter().copied().find(|g| in_group(&name, g)).unwrap_or(&[]);
        known.push(Known { name, length, group });
    }
}

fn in_group(name: &str, group: &[&str]) -> bool {
    group.iter().any(|member| name.starts_with(member) || name.ends_with(member))
}

fn alike(a: char, b: char) -> bool {
    a == b || LOOK_ALIKE.contains(&(a, b)) || LOOK_ALIKE.contains(&(b, a))
}

/// Whether `name` is the same as `earlier` but for one letter, an inserted one in the middle or a letter that
/// looks alike.
fn confusable(name: &str, length: usize, earlier: &Known) -> bool {
    let first = (name.chars().next(), earlier.name.chars().next());
    let starts_alike = matches!(first, (Some(a), Some(b)) if alike(a, b));
    if in_group(name, earlier.group) || !starts_alike || (length == MIN_NAME_LENGTH && earlier.length == MIN_NAME_LENGTH) {
        return false;
    }
    match earlier.length.cmp(&length) {
        Ordering::Greater => earlier.length - length == 1 && one_inserted(name, &earlier.name),
        Ordering::Less => length - earlier.length == 1 && one_inserted(&earlier.name, name),
        Ordering::Equal => one_differs(name, &earlier.name),
    }
}

/// Whether `long` is `short` with one letter added before its last letter.
fn one_inserted(short: &str, long: &str) -> bool {
    let (mut short, mut long) = (short.chars(), long.chars());
    while let (Some(a), Some(b)) = (short.next(), long.next()) {
        if a != b {
            return long.next().is_some_and(|next| a == next && short.eq(long));
        }
    }
    false
}

/// Whether two names of the same length differ in one letter, not counting two digits as different: a letter in the
/// middle, the last letter or the first letter, where the letter next to the end must not be an underscore, which
/// is how a family such as `foo_x` and `foo_y` or `x_foo` and `y_foo` is written.
fn one_differs(a: &str, b: &str) -> bool {
    let pairs: Vec<(char, char)> = a.chars().zip(b.chars()).collect();
    let differing: Vec<usize> =
        (0..pairs.len()).filter(|i| pairs[*i].0 != pairs[*i].1 && !(pairs[*i].0.is_numeric() && pairs[*i].1.is_numeric())).collect();
    let [at] = differing[..] else { return false };
    let last = pairs.len() - 1;
    match at {
        0 => pairs[1].0 != '_',
        _ if at == last => pairs[last - 1].0 != '_',
        _ => true,
    }
}
