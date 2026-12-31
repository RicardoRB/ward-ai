//! The one excuse of `insecure-random`: a generated character that only names a file which the same function then
//! creates anew. Another process that guesses the name can make the call fail, not reach the file. Everything that
//! the function does with the name or the path beyond that is reported, and so is any doubt.
use super::{Place, at_places, place};
use crate::domain::trees::{leaves, text};
use std::collections::{BTreeSet, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The words that say a value is kept from others: a variable named so is never excused.
const SECRET_NAMES: [&str; 6] = ["token", "secret", "password", "key", "session", "nonce"];

/// How far before the value the name stands in `name.push(value)`, and what must not stand before that.
const PUSHED_NAME: usize = 4;
const BEFORE_THE_NAME: usize = 5;

pub fn insecure_random(root: &SyntaxNode, matched: &BTreeSet<Place>) -> BTreeSet<Place> {
    let mut read = HashMap::new();
    let mut excused = BTreeSet::new();
    at_places(root, matched, &mut |node, above| {
        let function = above.iter().rev().find(|one| one.kind == "function_");
        let Some(function) = function.filter(|_| node.kind == "expression") else { return };
        let body = read.entry(place(function)).or_insert_with(|| Body::of(function));
        if names_a_new_file(body, place(node)) {
            excused.insert(place(node));
        }
    });
    excused
}

/// The tokens of one function, with where each starts and ends.
struct Body {
    at: Vec<Place>,
    tokens: Vec<String>,
}

impl Body {
    fn of(function: &SyntaxNode) -> Self {
        let mut found = Vec::new();
        leaves(function, &mut found);
        Self { at: found.iter().map(|one| place(one)).collect(), tokens: found.into_iter().map(text).collect() }
    }

    fn token(&self, index: usize) -> &str {
        self.tokens.get(index).map_or("", String::as_str)
    }

    fn is(&self, index: usize, wanted: &[&str]) -> bool {
        wanted.iter().enumerate().all(|(ahead, one)| self.token(index + ahead) == *one)
    }

    fn before(&self, index: usize, back: usize) -> &str {
        index.checked_sub(back).map_or("", |at| self.token(at))
    }

    /// Whether the tokens that end before `index` are `wanted`.
    fn preceded(&self, index: usize, wanted: &[&str]) -> bool {
        index.checked_sub(wanted.len()).is_some_and(|start| self.is(start, wanted))
    }
}

/// Whether the value at `random` is pushed to a name whose only use is the path of a file created anew.
fn names_a_new_file(body: &Body, random: Place) -> bool {
    let start = body.at.partition_point(|(from, _)| *from < random.0);
    let end = body.at.partition_point(|(from, _)| *from < random.1);
    if body.token(end) != ")" || !body.preceded(start, &[".", "push", "("]) {
        return false;
    }
    let name = body.before(start, PUSHED_NAME);
    let pushed = body.before(start, BEFORE_THE_NAME) != "." && plain(name);
    pushed && path_of(body, name).is_some_and(|path| only_opened_anew(body, path))
}

/// The variable that the one `join` of `name` makes, where the function does nothing else with the name than
/// build it.
fn path_of<'a>(body: &'a Body, name: &str) -> Option<&'a str> {
    let (mut declared, mut path) = (0, None);
    for index in uses(body, name)? {
        if declares_a_string(body, index) {
            declared += 1;
        } else if !builds(body, index) {
            if path.is_some() {
                return None;
            }
            path = Some(joined(body, index)?);
        }
    }
    path.filter(|_| declared == 1)
}

/// Where the function writes `name`; none when the name is secret or a string literal captures it.
fn uses(body: &Body, name: &str) -> Option<Vec<usize>> {
    let lower = name.to_ascii_lowercase();
    let secret = SECRET_NAMES.iter().any(|word| lower.contains(word));
    let captured = [format!("{{{name}}}"), format!("{{{name}:")];
    let in_literal = body.tokens.iter().any(|one| captured.iter().any(|form| one.contains(form.as_str())));
    (!secret && !in_literal).then(|| (0..body.tokens.len()).filter(|at| body.token(*at) == name).collect())
}

fn declares_a_string(body: &Body, index: usize) -> bool {
    body.before(index, 1) == "mut"
        && body.before(index, 2) == "let"
        && body.is(index + 1, &["=", "String", "::"])
        && matches!(body.token(index + 4), "new" | "with_capacity")
}

/// `name.push(..)`, `name.push_str(..)` and `name.len()`.
fn builds(body: &Body, index: usize) -> bool {
    body.before(index, 1) != "."
        && body.token(index + 1) == "."
        && matches!(body.token(index + 2), "push" | "push_str" | "len")
}

/// The `path` of `let path = dir.join(name);`, when `index` is that `name`.
fn joined(body: &Body, index: usize) -> Option<&str> {
    let back = if body.before(index, 1) == "&" { 2 } else { 1 };
    let joins = body.before(index, back) == "(" && body.before(index, back + 1) == "join" && body.before(index, back + 2) == ".";
    if !joins || !body.is(index + 1, &[")", ";"]) {
        return None;
    }
    let statement = (0..index).rev().find(|at| matches!(body.token(*at), ";" | "{" | "}"))? + 1;
    let path = body.token(statement + 1);
    (body.token(statement) == "let" && body.token(statement + 2) == "=" && plain(path)).then_some(path)
}

/// Whether the path is written twice: where it is made, and where it is opened as a new file.
fn only_opened_anew(body: &Body, path: &str) -> bool {
    let Some(uses) = uses(body, path) else { return false };
    let [made, opened] = uses.as_slice() else { return false };
    body.before(*made, 1) == "let" && opens_anew(body, *opened)
}

/// `File::create_new(&path)` or `OpenOptions::new()..create_new(true)..open(&path)`.
fn opens_anew(body: &Body, index: usize) -> bool {
    let back = if body.before(index, 1) == "&" { 2 } else { 1 };
    if body.before(index, back) != "(" || body.token(index + 1) != ")" {
        return false;
    }
    let call = body.before(index, back + 1);
    match body.before(index, back + 2) {
        "::" => body.preceded(index.saturating_sub(back), &["File", "::", "create_new"]),
        "." => call == "open" && options_create_new(body, index.saturating_sub(back + 2)),
        _ => false,
    }
}

/// Walks the chain that ends before the `.` at `dot` back to `OpenOptions::new()`, which must say
/// `create_new(true)` once.
fn options_create_new(body: &Body, mut dot: usize) -> bool {
    let mut anew = Vec::new();
    loop {
        let Some(open) = opening(body, dot) else { return false };
        let method = body.before(open, 1);
        if method == "create_new" {
            anew.push(body.is(open + 1, &["true", ")"]));
        }
        match body.before(open, 2) {
            "." => dot = open.saturating_sub(2),
            "::" => return body.preceded(open, &["OpenOptions", "::", "new"]) && anew == [true],
            _ => return false,
        }
    }
}

/// The `(` of the `)` just before `index`.
fn opening(body: &Body, index: usize) -> Option<usize> {
    let mut depth = 0_usize;
    if body.before(index, 1) != ")" {
        return None;
    }
    (0..index).rev().find(|at| {
        match body.token(*at) {
            ")" => depth += 1,
            "(" => depth -= 1,
            _ => {}
        }
        depth == 0
    })
}

/// A variable, not a keyword position or a pattern.
fn plain(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
}
