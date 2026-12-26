//! Checks of `try` statements: their handlers and the `raise` statements inside them.
use super::helpers::{is_token, of_kinds};
use super::statements::{words, body, block_of, has_token};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::text;

pub(super) fn handlers(statement: &SyntaxNode) -> Vec<(&SyntaxNode, &SyntaxNode)> {
    let kids = &statement.children;
    kids.iter()
        .enumerate()
        .filter(|(_, c)| c.kind == "except_clause")
        .filter_map(|(at, clause)| kids.get(at + 2).filter(|b| b.kind == "block").map(|b| (clause, b)))
        .collect()
}

pub(super) fn bound_name(clause: &SyntaxNode) -> Option<String> {
    let at = clause.children.iter().position(|c| is_token(c, "as"))?;
    clause.children.get(at + 1).map(text)
}

fn raises_in<'t>(node: &'t SyntaxNode, out: &mut Vec<&'t SyntaxNode>) {
    for child in &node.children {
        match child.kind.as_str() {
            "raise_stmt" => out.push(child),
            "try_stmt" | "funcdef" | "classdef" | "lambdef" => {}
            _ => raises_in(child, out),
        }
    }
}

/// The builtin classes that catch an instance of the builtin exception `raised`, beyond itself.
fn builtin_bases(raised: &str) -> &'static [&'static str] {
    match raised {
        "KeyError" | "IndexError" => &["LookupError"],
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => &["ArithmeticError"],
        "UnicodeError" | "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => &["ValueError"],
        "NotImplementedError" | "RecursionError" => &["RuntimeError"],
        "FileNotFoundError" | "PermissionError" | "TimeoutError" | "ConnectionError" | "FileExistsError" | "IsADirectoryError" => {
            &["OSError", "IOError", "EnvironmentError"]
        }
        _ => &[],
    }
}

/// The class names an `except` clause lists, or `None` for a bare `except:`.
fn caught_names(clause: &SyntaxNode) -> Option<Vec<String>> {
    let listed: Vec<String> = clause
        .children
        .iter()
        .skip(1)
        .take_while(|c| !is_token(c, "as") && !is_token(c, ":"))
        .flat_map(words)
        .filter(|word| word.starts_with(|c: char| c.is_alphabetic() || c == '_'))
        .collect();
    (!listed.is_empty()).then_some(listed)
}

/// The class a `raise` builds, when it names one (`raise Error(...)` or `raise mod.Error`).
fn raised_class(statement: &SyntaxNode) -> Option<String> {
    let expression = statement.children.get(1)?;
    let head: Vec<String> = words(expression).into_iter().take_while(|w| w != "(").collect();
    head.last().filter(|name| name.starts_with(|c: char| c.is_uppercase())).cloned()
}

/// Whether some handler of the `try` could catch `raised`: a bare or broad handler, one that names the class, or a builtin base.
fn handler_catches(try_statement: &SyntaxNode, raised: &SyntaxNode) -> bool {
    let Some(class) = raised_class(raised) else { return true };
    handlers(try_statement).into_iter().any(|(clause, _)| {
        caught_names(clause).is_none_or(|names| {
            names.iter().any(|name| *name == class || name == "Exception" || name == "BaseException" || builtin_bases(&class).contains(&name.as_str()))
        })
    })
}

/// A `raise` of an exception inside a `try` block whose handlers can catch it.
#[must_use]
pub fn raise_within_try(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|v| v.node.children.iter().any(|c| c.kind == "except_clause"))
        .filter_map(|v| block_of(v.node).map(|block| (v.node, block)))
        .flat_map(|(statement, block)| {
            let mut found = Vec::new();
            raises_in(block, &mut found);
            found
                .into_iter()
                .filter(|r| r.children.len() > 1 && handler_catches(statement, r))
                .map(|r| Hit::at(r.span))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// A `try` whose handlers all only re-raise, so it changes nothing.
#[must_use]
pub fn useless_try_except(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .filter(|v| {
            let found = handlers(v.node);
            !found.is_empty()
                && !has_token(v.node, "else")
                && !has_token(v.node, "finally")
                && found.iter().all(|(_, block)| {
                    matches!(body(block).as_slice(), [only] if only.kind == "raise_stmt" && only.children.len() == 1)
                })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

/// `raise name` of the caught exception, which a bare `raise` writes without the extra frame.
#[must_use]
pub fn verbose_raise(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["try_stmt"])
        .into_iter()
        .flat_map(|v| {
            handlers(v.node)
                .into_iter()
                .filter_map(|(clause, block)| bound_name(clause).map(|name| (name, block)))
                .flat_map(|(name, block)| {
                    let mut found = Vec::new();
                    raises_in(block, &mut found);
                    found
                        .into_iter()
                        .filter(|r| words(r) == ["raise", name.as_str()])
                        .map(|r| Hit::at(r.span))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}
