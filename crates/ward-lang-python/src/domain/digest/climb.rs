//! Climbs from a value through what only carries it on to the first node that does something with
//! it, and says what that use is: also the uses in an operation and in an assignment.

use super::chains::in_chain;
use super::tree::{OPEN_INDEX, SINGLE, collapse, text};
use super::{DigestUse, Kind};
use regex::Regex;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;

const ATOM_EXPR: &str = "atom_expr";
const EQUALS: &str = "'='";
const ANNASSIGN: &str = "annassign";
const BINARY: usize = 3;
const WRAPPERS: [&str; 13] = [
    "name",
    "test",
    "or_test",
    "and_test",
    "not_test",
    "argument",
    "arglist",
    "subscript_",
    "subscriptlist",
    "star_expr",
    "testlist",
    "testlist_comp",
    "testlist_star_expr",
];
const CARRIERS: [&str; 5] = ["argument", "arglist", "or_test", "and_test", "test"];
static EXTENSION: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"^[rRbBuU]*(['"])\.[A-Za-z0-9]+(['"])$"#).ok());

/// Where the climb goes next: a final use, or the index of the node that is now the value.
pub(super) enum Step {
    Done(DigestUse),
    Up(usize),
}

fn done(kind: Kind, detail: &str) -> Step {
    Step::Done(DigestUse::of(kind, detail))
}

/// Climbs from the node at `from` of the path, the first of the value.
pub(super) fn climb(path: &[&SyntaxNode], from: usize) -> DigestUse {
    let mut index = from;
    while index > 0 {
        match step(path, index) {
            Step::Done(found) => return found,
            Step::Up(next) => index = next,
        }
    }
    DigestUse::of(Kind::Unknown, "the top of the file")
}

fn step(path: &[&SyntaxNode], index: usize) -> Step {
    let parent = path[index - 1];
    let value = path[index];
    match parent.kind.as_str() {
        "expr_stmt" => assignment(parent, value),
        "return_stmt" => done(Kind::Escape, "returned"),
        "if_stmt" | "while_stmt" | "assert_stmt" => done(Kind::Benign, "tested for truth"),
        _ => expression(path, index),
    }
}

fn expression(path: &[&SyntaxNode], index: usize) -> Step {
    let parent = path[index - 1];
    let value = path[index];
    match parent.kind.as_str() {
        ATOM_EXPR => {
            let child = parent
                .children
                .iter()
                .position(|part| std::ptr::eq(part, value))
                .unwrap_or(0);
            in_chain(path, index - 1, child)
        }
        "comparison" => branching(parent, index - 1, Kind::Security, "compared"),
        "expr" => arithmetic(parent, value, index - 1),
        "namedexpr_test" => branching(parent, index - 1, Kind::Neutral, "assigned"),
        "atom" => atom(parent, index - 1),
        "trailer" => Step::Up(index - 1),
        _ => other(parent, index - 1),
    }
}

/// A node with one child only carries the value; with more it makes the use.
fn branching(parent: &SyntaxNode, up: usize, kind: Kind, detail: &str) -> Step {
    if parent.children.len() == SINGLE {
        Step::Up(up)
    } else {
        done(kind, detail)
    }
}

fn other(parent: &SyntaxNode, up: usize) -> Step {
    let kind = parent.kind.as_str();
    let carries = (WRAPPERS.contains(&kind) && parent.children.len() == SINGLE)
        || CARRIERS.contains(&kind);
    if carries {
        Step::Up(up)
    } else {
        done(Kind::Unknown, &format!("a {kind}"))
    }
}

fn atom(parent: &SyntaxNode, up: usize) -> Step {
    let first = parent.children.first().map_or("", |node| node.kind.as_str());
    if first == OPEN_INDEX || first == "'{'" {
        done(Kind::Unknown, "a list, a set or a dict")
    } else {
        Step::Up(up)
    }
}

fn arithmetic(parent: &SyntaxNode, value: &SyntaxNode, up: usize) -> Step {
    let parts = &parent.children;
    if parts.len() == SINGLE {
        return Step::Up(up);
    }
    let operator = if parts.len() == BINARY { text(&parts[1]) } else { "" };
    if operator == "+" && is_extension(other_operand(parts, value)) {
        return done(Kind::Benign, "the stem of a file name");
    }
    if operator == "+" || operator == "%" {
        Step::Up(up)
    } else {
        done(Kind::Unknown, "arithmetic")
    }
}

fn other_operand<'t>(parts: &'t [SyntaxNode], value: &SyntaxNode) -> &'t SyntaxNode {
    if std::ptr::eq(&parts[0], value) {
        &parts[2]
    } else {
        &parts[0]
    }
}

fn is_extension(operand: &SyntaxNode) -> bool {
    let leaf = collapse(operand);
    leaf.kind == "STRING"
        && EXTENSION
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(text(leaf)) && quotes_match(text(leaf)))
}

/// The pattern cannot say that the closing quote equals the opening one; this does.
fn quotes_match(word: &str) -> bool {
    let body = word.trim_start_matches(['r', 'R', 'b', 'B', 'u', 'U']);
    body.chars().next() == body.chars().last()
}

fn assignment(statement: &SyntaxNode, value: &SyntaxNode) -> Step {
    let parts = &statement.children;
    if parts.len() == SINGLE {
        return done(Kind::Neutral, "dropped");
    }
    let second = parts[1].kind.as_str();
    if second != EQUALS && second != ANNASSIGN {
        return done(Kind::Unknown, "an augmented assignment");
    }
    let in_value = std::ptr::eq(&parts[parts.len() - 1], value) || second == ANNASSIGN;
    if in_value && only_names(parts) {
        done(Kind::Neutral, "assigned")
    } else {
        done(Kind::Unknown, "stored in a field or an item")
    }
}

fn only_names(parts: &[SyntaxNode]) -> bool {
    parts[..parts.len() - 1]
        .iter()
        .filter(|part| part.kind != EQUALS && part.kind != ANNASSIGN)
        .all(|part| collapse(part).kind == "NAME")
}
