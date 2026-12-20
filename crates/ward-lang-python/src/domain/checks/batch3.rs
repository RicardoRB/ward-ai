//! Returns, handlers, argument lists and boolean conditions.
use crate::domain::syntax::BINARY_PARTS;
use super::bodies::{child, own_scope};
use super::helpers::{MethodSignature, decorated_with, module_definitions, of_kinds, split_list};
use super::shapes::{matching_close, statements, top_level_arguments};
use super::support::{FindBoxed, Hit, Pattern, java_pattern};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{leaves, text};

/// The children of a loop target `key, group`: the key, the comma and the group.
const LOOP_TARGET_TOKENS: usize = 3;
/// The keyword that opens a lambda; its parameters start right after it.
const LAMBDA_KEYWORD: &str = "lambda";

const RETURN: &str = "return_stmt";
const DESCEND: [&str; 5] = ["block", "stmt", "simple_stmts", "simple_stmt", "flow_stmt"];

fn last_part(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().rfind(|c| !c.children.is_empty())
}

fn last_statement(function: &SyntaxNode) -> Option<&SyntaxNode> {
    let mut block = child(function, "block");
    while let Some(current) = block {
        let last = last_part(current)?;
        if last.kind == RETURN {
            return Some(last);
        }
        block = DESCEND.contains(&last.kind.as_str()).then_some(last);
    }
    None
}

/// A bare `return` as the last statement of a function with no other return.
#[must_use]
pub fn useless_return(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter_map(|visit| {
            let last = last_statement(visit.node)?;
            let bare = matches!(text(last).as_str(), "return" | "returnNone");
            // As the only statement, the return is what keeps the body from being empty.
            let in_block = leaves(child(visit.node, "block")?)
                .into_iter()
                .filter(|l| !matches!(l.kind.as_str(), "NEWLINE" | "INDENT" | "DEDENT"))
                .count();
            let sole = in_block == leaves(last).len();
            (bare && !sole && own_scope(visit.node, &[RETURN]).len() == 1).then(|| Hit::at(last.span))
        })
        .collect()
}

fn bare_assignment_expression(node: &SyntaxNode) -> bool {
    let mut current = node;
    while current.kind != "namedexpr_test" {
        let operands: Vec<&SyntaxNode> = current
            .children
            .iter()
            .filter(|c| !c.children.is_empty())
            .collect();
        if operands.len() != 1 {
            return false;
        }
        current = operands[0];
    }
    current.children.len() == BINARY_PARTS
}

/// An assignment expression used as a whole statement.
#[must_use]
pub fn named_expr_without_context(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["expr_stmt"])
        .into_iter()
        .filter(|v| v.node.children.len() == 1 && bare_assignment_expression(v.node))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

static IDENT: Pattern = Pattern::new(|| java_pattern("^[A-Za-z_]\\w*$"));

/// A call whose argument names are the parameters of its module-level function, reordered.
#[must_use]
pub fn argument_order(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let definitions = module_definitions(root);
    let mut found = Vec::new();
    for visit in of_kinds(root, &["atom_expr"]) {
        let source = text(visit.node);
        let Some((callee, arguments)) = plain_call(&source) else {
            continue;
        };
        let out_of_order = definitions
            .get(callee)
            .filter(|d| d.kind == "funcdef")
            .and_then(|d| MethodSignature::of(d))
            .is_some_and(|sig| reordered(&sig, &split_list(arguments)));
        if out_of_order {
            found.push(Hit::at(visit.node.span));
        }
    }
    found
}

pub(super) fn plain_call(source: &str) -> Option<(&str, &str)> {
    let open = source.find('(')?;
    let callee = &source[..open];
    let word = !callee.is_empty() && callee.chars().all(|c| c.is_alphanumeric() || c == '_');
    let close = matching_close(source, open)?;
    (word && close == source.len() - 1).then(|| (callee, &source[open + 1..close]))
}

fn reordered(signature: &MethodSignature, arguments: &[String]) -> bool {
    let parameters = signature.positional_names();
    let plain = !signature.varargs && !signature.kwargs && signature.keyword_only.is_empty();
    let same: HashSet<&str> = arguments.iter().map(String::as_str).collect();
    let expected: HashSet<&str> = parameters.iter().copied().collect();
    plain
        && !arguments.is_empty()
        && arguments.iter().all(|a| IDENT.is_whole_match(a))
        && arguments.len() == parameters.len()
        && same == expected
        && arguments
            .iter()
            .map(String::as_str)
            .ne(parameters.iter().copied())
}

/// A handler for an exception type an earlier handler of the same `try` already catches.
#[must_use]
pub fn duplicate_handler(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["try_stmt"]) {
        let mut seen = HashSet::new();
        for clause in visit
            .node
            .children
            .iter()
            .filter(|c| c.kind == "except_clause")
        {
            if !seen.insert(exception_type(clause)) {
                found.push(Hit::at(clause.span));
            }
        }
    }
    found
}

fn exception_type(clause: &SyntaxNode) -> String {
    let mut kind = String::new();
    let mut started = false;
    for leaf in leaves(clause) {
        let word = text(leaf);
        if started {
            if word == "as" {
                break;
            }
            kind.push_str(&word);
        } else {
            started = word == "except";
        }
    }
    kind
}

fn repeats(source: &str) -> usize {
    let mut seen = HashSet::new();
    split_list(&source[1..source.len() - 1])
        .into_iter()
        .filter(|item| {
            let first = item.chars().next();
            let literal = first.is_some_and(|c| c == '"' || c == '\'' || c.is_ascii_digit());
            literal && !seen.insert(item.clone())
        })
        .count()
}

/// A set display that repeats a literal, once per repeat.
#[must_use]
pub fn set_duplicates(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for visit in of_kinds(root, &["atom"]) {
        let source = text(visit.node);
        let set = source.starts_with('{')
            && source.ends_with('}')
            && !source.contains(':')
            && !source.contains("for")
            && source.chars().count() > 2;
        if set {
            found.extend((0..repeats(&source)).map(|_| Hit::at(visit.node.span)));
        }
    }
    found
}

/// An `elif` or `else` after a branch that ends with `jump` (`return`, `raise`, ...).
pub fn else_after_jump(jump: String) -> FindBoxed {
    Box::new(move |root, _| {
        let mut found = Vec::new();
        for visit in of_kinds(root, &["if_stmt"]) {
            let mut last_block: Option<&SyntaxNode> = None;
            for node in &visit.node.children {
                if node.kind == "block" {
                    last_block = Some(node);
                } else if let Some(block) =
                    last_block.filter(|_| matches!(text(node).as_str(), "elif" | "else"))
                {
                    if ends_with_jump(block, &jump) {
                        found.push(Hit::at(node.span));
                    }
                    last_block = None;
                }
            }
        }
        found
    })
}

fn ends_with_jump(block: &SyntaxNode, jump: &str) -> bool {
    statements(block)
        .last()
        .and_then(|s| leaves(s).first().copied())
        .and_then(|leaf| leaf.fields.get("text"))
        .is_some_and(|word| word == jump)
}

static GROUPBY: Pattern = Pattern::new(|| java_pattern("^(itertools\\.)?groupby\\("));

/// The group of an `itertools.groupby` loop read a second time in the body.
#[must_use]
pub fn groupby_reuse(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["for_stmt"])
        .into_iter()
        .filter_map(|visit| second_use(visit.node).map(|leaf| Hit::at(leaf.span)))
        .collect()
}

fn second_use(node: &SyntaxNode) -> Option<&SyntaxNode> {
    let kids = &node.children;
    let target = leaves(kids.get(1)?);
    let iterates = (1..kids.len().saturating_sub(1))
        .find(|&i| text(&kids[i]) == "in")
        .is_some_and(|i| GROUPBY.is_match(&text(&kids[i + 1])));
    if target.len() != LOOP_TARGET_TOKENS || !iterates {
        return None;
    }
    let group = text(target[2]);
    let body = kids.iter().find(|c| c.kind == "block")?;
    leaves(body).into_iter().filter(|l| text(l) == group).nth(1)
}

fn parameter_items(function: &SyntaxNode) -> Vec<String> {
    let source = text(function);
    let lambda = function.kind == "lambdef";
    let open = if lambda { Some(LAMBDA_KEYWORD.len() - 1) } else { source.find('(') };
    let close = if lambda {
        source.find(':')
    } else {
        open.and_then(|o| matching_close(&source, o))
    };
    match (open, close) {
        (Some(o), Some(c)) if c > o => top_level_arguments(&source[o + 1..c]),
        _ => Vec::new(),
    }
}

/// A function or lambda that declares one parameter name twice.
#[must_use]
pub fn duplicate_argument_name(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef", "lambdef"])
        .into_iter()
        .filter(|v| repeats_name(v.node))
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn repeats_name(function: &SyntaxNode) -> bool {
    let mut seen = HashSet::new();
    parameter_items(function).iter().any(|item| {
        let name: String = item
            .trim_start_matches('*')
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        let starts = name
            .chars()
            .next()
            .is_some_and(|c| c.is_alphabetic() || c == '_');
        starts && !seen.insert(name)
    })
}

/// A parameter with a default before `*args`, with positional parameters after the `/`.
#[must_use]
pub fn keyword_arg_before_vararg(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            child(v.node, "parameters").is_some_and(|p| {
                let source = text(p);
                let inner = source.trim();
                let inner = inner.get(1..inner.len().saturating_sub(1)).unwrap_or("");
                keyword_before_vararg(&split_list(inner))
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn keyword_before_vararg(items: &[String]) -> bool {
    let Some(vararg) = items
        .iter()
        .position(|i| i.starts_with('*') && !i.starts_with("**") && i.len() > 1)
    else {
        return false;
    };
    if !items[..vararg].iter().any(|i| i.contains('=')) {
        return false;
    }
    items
        .iter()
        .position(|i| i == "/")
        .is_none_or(|slash| vararg > slash + 1)
}

/// A method declared without any parameter, unless it is a `staticmethod`.
#[must_use]
pub fn no_method_argument(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["funcdef"])
        .into_iter()
        .filter(|v| {
            direct_method(&v.ancestors)
                && child(v.node, "parameters").is_some_and(|p| text(p).trim() == "()")
                && !decorated_with(&v.ancestors, "staticmethod")
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn direct_method(ancestors: &[&SyntaxNode]) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|a| matches!(a.kind.as_str(), "funcdef" | "classdef" | "lambdef"))
        .is_some_and(|a| a.kind == "classdef")
}

static STRIP_LITERAL: Pattern =
    Pattern::new(|| java_pattern("^[rRbBuU]{0,2}(\"\"\"|'''|\"|')(?s:(.*))\\1$"));

/// `strip`, `lstrip` or `rstrip` given a string that repeats a character.
#[must_use]
pub fn strip_characters(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v| {
            let parts = &v.node.children;
            (1..parts.len().saturating_sub(1))
                .any(|i| is_strip_access(&parts[i]) && repeats_character(&parts[i + 1]))
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn is_strip_access(trailer: &SyntaxNode) -> bool {
    let l = leaves(trailer);
    trailer.kind == "trailer"
        && l.len() == 2
        && text(l[0]) == "."
        && matches!(text(l[1]).as_str(), "strip" | "lstrip" | "rstrip")
}

fn repeats_character(call: &SyntaxNode) -> bool {
    let l = leaves(call);
    if l.len() != BINARY_PARTS || l[1].kind != "STRING" {
        return false;
    }
    let literal = text(l[1]);
    let Some(captures) = STRIP_LITERAL.captures(&literal) else {
        return false;
    };
    let body = captures.text(2);
    if body.contains('\\') {
        return false;
    }
    body.chars().collect::<HashSet<_>>().len() != body.chars().count()
}

static IDENTIFIER: Pattern = Pattern::new(|| java_pattern("[A-Za-z_]\\w*"));

/// `x and True` or `x or False` inside an `if` or `while` condition.
#[must_use]
pub fn simplifiable_condition(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    of_kinds(root, &["and_test", "or_test"])
        .into_iter()
        .filter(|v| {
            v.ancestors
                .iter()
                .any(|a| matches!(a.kind.as_str(), "if_stmt" | "while_stmt"))
                && simplifies(v.node)
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

fn simplifies(operation: &SyntaxNode) -> bool {
    let (operator, neutral) = if operation.kind == "and_test" {
        ("and", "True")
    } else {
        ("or", "False")
    };
    let mut operands = Vec::new();
    let mut has_operator = false;
    for node in &operation.children {
        let word = text(node);
        if node.children.is_empty() && word == operator {
            has_operator = true;
        } else {
            operands.push(word);
        }
    }
    has_operator
        && operands.len() == 2
        && operands.iter().any(|o| o == neutral)
        && operands
            .iter()
            .any(|o| o != neutral && IDENTIFIER.is_whole_match(o))
}
