//! The one excuse of `insecure-random`: a generated character that only names a file which the same function then
//! creates anew. Another process that guesses the name can make the call fail, not reach the file. The path may
//! also be returned with the file it opened and named in the error of that open. Everything else that the function
//! does with the name or the path is reported, and so is any doubt.
use super::opened::{opened_anew, returned_with_the_file, named_in_its_error};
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

/// The tokens of one function, with where each starts and ends, and where its closures and async blocks stand.
pub(super) struct Body {
    at: Vec<Place>,
    tokens: Vec<String>,
    inner: Vec<Place>,
}

impl Body {
    fn of(function: &SyntaxNode) -> Self {
        let mut found = Vec::new();
        leaves(function, &mut found);
        let inner = ["closureExpression", "asyncBlockExpression"]
            .into_iter()
            .flat_map(|kind| every(function, kind))
            .map(place)
            .collect();
        Self { at: found.iter().map(|one| place(one)).collect(), tokens: found.into_iter().map(text).collect(), inner }
    }

    /// Whether a closure or an async block of the function holds the token, so that leaving it is not leaving the
    /// function.
    pub(super) fn is_inside_a_closure(&self, index: usize) -> bool {
        let at = self.at.get(index).map_or(0, |one| one.0);
        self.inner.iter().any(|(from, to)| *from <= at && at < *to)
    }

    pub(super) fn len(&self) -> usize {
        self.tokens.len()
    }

    pub(super) fn token(&self, index: usize) -> &str {
        self.tokens.get(index).map_or("", String::as_str)
    }

    pub(super) fn is(&self, index: usize, wanted: &[&str]) -> bool {
        wanted.iter().enumerate().all(|(ahead, one)| self.token(index + ahead) == *one)
    }

    pub(super) fn before(&self, index: usize, back: usize) -> &str {
        index.checked_sub(back).map_or("", |at| self.token(at))
    }

    /// Whether the tokens that end before `index` are `wanted`.
    pub(super) fn preceded(&self, index: usize, wanted: &[&str]) -> bool {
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

/// Where the function writes `name`, not inside a string literal; none when the name is secret.
fn written(body: &Body, name: &str) -> Option<Vec<usize>> {
    let lower = name.to_ascii_lowercase();
    let secret = SECRET_NAMES.iter().any(|word| lower.contains(word));
    let captured = captures(name);
    let found = (0..body.len()).filter(|at| {
        body.token(*at) == name || captured.iter().any(|form| body.token(*at).contains(form.as_str()))
    });
    (!secret).then(|| found.collect())
}

/// How a format string writes the value of `name` itself.
fn captures(name: &str) -> [String; 2] {
    [format!("{{{name}}}"), format!("{{{name}:")]
}

/// The places of a name that only its own text writes: a capture in a string literal shows the value.
fn uses(body: &Body, name: &str) -> Option<Vec<usize>> {
    written(body, name).filter(|all_of| all_of.iter().all(|at| body.token(*at) == name))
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

/// Whether the path is made once, opened as a new file once, and otherwise only returned with that file or named in
/// the error of that open.
fn only_opened_anew(body: &Body, path: &str) -> bool {
    let Some(written) = written(body, path) else { return false };
    let [made, after @ ..] = written.as_slice() else { return false };
    let mut opens = after.iter().filter_map(|at| opened_anew(body, *at).map(|open| (*at, open)));
    let (Some((opened, open)), None) = (opens.next(), opens.next()) else { return false };
    body.before(*made, 1) == "let"
        && after.iter().all(|at| {
            *at == opened || returned_with_the_file(body, &open, *at) || named_in_its_error(body, &open, *at)
        })
}

fn every<'a>(node: &'a SyntaxNode, kind: &str) -> Vec<&'a SyntaxNode> {
    let mut found: Vec<&SyntaxNode> = node.children.iter().flat_map(|below| every(below, kind)).collect();
    if node.kind == kind {
        found.push(node);
    }
    found
}

/// A variable, not a keyword position or a pattern.
fn plain(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase() || c == '_')
}
