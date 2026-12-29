//! Magic numbers: a numeric literal other than -1, 0, 1, 2 and 100 (and their float forms) that
//! is an operand of a comparison or of arithmetic, a call argument or a dict value.
//!
//! Left alone: the value of a module or class constant (`TIMEOUT = 30 * 60`), parameter and
//! lambda defaults, decorator arguments, subscripts and slices (`x[3]`, `Literal[3]`), the radix
//! of `int(...)`, operands of bitwise operators, `sys.version_info` comparisons, `__hash__`, test
//! files (`tests/`, `test_*.py`, `*_test.py`, `conftest.py`) and test functions and classes.
//!
//! A single digit compared with a length is also left alone, whether the length is written there
//! (`len(rv) == 3`) or held by a local that only ever holds one (`size = len(rv)`, then
//! `size == 3`); see `length_locals`.
use super::helpers::{bare_name, is_token, unwrap_any};
use super::length_locals::is_length;
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Sources, Visit, text, visits};

const IGNORED: [f64; 5] = [-1.0, 0.0, 1.0, 2.0, 100.0];
const ARITHMETIC: [&str; 7] = ["+", "-", "*", "/", "//", "%", "**"];
const AUGMENTED: [&str; 7] = ["+=", "-=", "*=", "/=", "//=", "%=", "**="];
const VERSION_READERS: [&str; 2] = ["sys.version_info", "version_info"];
/// Keywords that declare the size of a stored field (`Column(String(length=128))`,
/// `CharField(max_length=36)`); their value is the declaration, not a magic number.
const SIZE_KEYWORDS: [&str; 5] = ["length", "max_length", "min_length", "max_digits", "decimal_places"];
const RADIX_CALLEE: &str = "int";

/// What the climb from a number to the node that gives it a role decides.
enum Step {
    /// The number is the whole of this node: look at its parent.
    Up,
    /// The number is a magic number in the role this node gives it.
    Report,
    /// The role of the number is not one that is reported.
    Exempt,
}

/// Each magic number of the file.
#[must_use]
pub fn magic_number(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    if in_test_file(unit.path()) {
        return Vec::new();
    }
    visits(root, &|kind| kind == "NUMBER")
        .iter()
        .filter_map(hit)
        .collect()
}

fn in_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "conftest.py" || !Sources::Main.admits(path)
}

fn hit(visit: &Visit<'_>) -> Option<Hit> {
    if exempt_scope(visit) {
        return None;
    }
    let (negative, role) = climb(visit);
    if !matches!(role, Step::Report) {
        return None;
    }
    let written = text(visit.node);
    if ignored(&written, negative.is_some()) {
        return None;
    }
    Some(match negative {
        Some(unary) => Hit::with(unary.span, format!("-{written}")),
        None => Hit::with(visit.node.span, written),
    })
}

/// The unary minus that applies to the number, and the role of the number.
fn climb<'t>(visit: &Visit<'t>) -> (Option<&'t SyntaxNode>, Step) {
    let mut negative = None;
    let mut child = visit.node;
    for parent in visit.ancestors.iter().rev().copied() {
        match step(parent, child, visit) {
            Step::Up => {
                if is_minus(parent) {
                    negative = Some(parent);
                }
                child = parent;
            }
            decided => return (negative, decided),
        }
    }
    (negative, Step::Exempt)
}

fn is_minus(node: &SyntaxNode) -> bool {
    node.kind == "expr" && node.children.len() == 2 && is_token(&node.children[0], "-")
}

fn step(parent: &SyntaxNode, child: &SyntaxNode, visit: &Visit<'_>) -> Step {
    match parent.kind.as_str() {
        "atom" | "testlist_star_expr" | "testlist" | "test" | "or_test" | "and_test"
        | "not_test" | "namedexpr_test" | "testlist_comp" | "arglist" | "star_expr" => Step::Up,
        "argument" => argument_step(parent, child),
        "expr" => expression_step(parent),
        "comparison" => comparison_step(parent, &visit.ancestors),
        "atom_expr" => receiver_step(parent, child),
        "trailer" => trailer_step(parent),
        "dictorsetmaker" => dictionary_step(parent, child),
        "expr_stmt" => assignment_step(parent, child),
        _ => Step::Exempt,
    }
}

/// The value of a size keyword (`max_length=36`) is exempt; any other argument is transparent.
fn argument_step(argument: &SyntaxNode, child: &SyntaxNode) -> Step {
    let parts = &argument.children;
    let keyword = match parts.as_slice() {
        [name, equals, value] if is_token(equals, "=") && std::ptr::eq(value, child) => text(name),
        _ => return Step::Up,
    };
    if SIZE_KEYWORDS.contains(&keyword.as_str()) { Step::Exempt } else { Step::Up }
}

fn expression_step(expression: &SyntaxNode) -> Step {
    match expression.children.as_slice() {
        [_] => Step::Up,
        [sign, _] if is_token(sign, "-") || is_token(sign, "+") || is_token(sign, "~") => Step::Up,
        [_, operator, _] if ARITHMETIC.iter().any(|op| is_token(operator, op)) => Step::Report,
        _ => Step::Exempt,
    }
}

fn comparison_step(comparison: &SyntaxNode, ancestors: &[&SyntaxNode]) -> Step {
    if !comparison.children.iter().any(|part| part.kind == "comp_op") {
        return Step::Up;
    }
    let reads_version = comparison
        .children
        .iter()
        .filter(|part| part.kind != "comp_op")
        .any(|operand| {
            let spelled = text(operand);
            VERSION_READERS.iter().any(|reader| spelled.starts_with(reader))
        });
    if reads_version || arity_check(comparison, ancestors) { Step::Exempt } else { Step::Report }
}

/// `len(t) == 3`: a single digit compared with the length of a value checks the arity of a tuple
/// or a sequence form, and a name would add nothing; a larger limit (`len(email) > 320`) is
/// reported. A local that only holds the length counts as the length itself.
fn arity_check(comparison: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let [left, operator, right] = comparison.children.as_slice() else {
        return false;
    };
    let ordering = ["==", "!=", "<", "<=", ">", ">="].contains(&text(operator).trim());
    let checks = |digit, length| single_digit(digit) && is_length(length, ancestors);
    ordering && (checks(right, left) || checks(left, right))
}

fn single_digit(operand: &SyntaxNode) -> bool {
    let leaf = unwrap_any(operand);
    leaf.kind == "NUMBER" && text(leaf).len() == 1
}

/// A number that starts a chain (`5 .real`) is a receiver; one inside a call's parentheses is an
/// argument, reported unless the call is `int(...)`.
fn receiver_step(chain: &SyntaxNode, child: &SyntaxNode) -> Step {
    let Some(index) = chain.children.iter().position(|part| std::ptr::eq(part, child)) else {
        return Step::Exempt;
    };
    if index == 0 {
        return if chain.children.len() == 1 { Step::Up } else { Step::Exempt };
    }
    if !is_call(child) {
        return Step::Exempt;
    }
    let callee: String = chain.children[..index].iter().map(text).collect();
    if callee == RADIX_CALLEE { Step::Exempt } else { Step::Report }
}

fn is_call(trailer: &SyntaxNode) -> bool {
    trailer.kind == "trailer" && trailer.children.first().is_some_and(|open| is_token(open, "("))
}

fn trailer_step(trailer: &SyntaxNode) -> Step {
    if is_call(trailer) { Step::Up } else { Step::Exempt }
}

/// A dict value is reported, a dict key is not, and a set element takes the role of the set.
fn dictionary_step(maker: &SyntaxNode, child: &SyntaxNode) -> Step {
    let parts = &maker.children;
    let Some(index) = parts.iter().position(|part| std::ptr::eq(part, child)) else {
        return Step::Exempt;
    };
    if index > 0 && is_token(&parts[index - 1], ":") {
        Step::Report
    } else if parts.get(index + 1).is_some_and(|next| is_token(next, ":")) {
        Step::Exempt
    } else {
        Step::Up
    }
}

/// Only the right side of an arithmetic augmented assignment (`total += 30`) is a role.
fn assignment_step(statement: &SyntaxNode, child: &SyntaxNode) -> Step {
    let Some(operator) = statement.children.iter().find(|part| part.kind == "augassign") else {
        return Step::Exempt;
    };
    let on_right = !std::ptr::eq(child, &statement.children[0]) && !std::ptr::eq(child, operator);
    let arithmetic = AUGMENTED.iter().any(|op| text(operator) == *op);
    if on_right && arithmetic { Step::Report } else { Step::Exempt }
}

/// Whether the number sits where no number is reported, whatever its role: a decorator, a default
/// or annotation of a parameter, `__hash__`, a test, or the value of a constant.
fn exempt_scope(visit: &Visit<'_>) -> bool {
    visit.ancestors.iter().enumerate().any(|(index, ancestor)| match ancestor.kind.as_str() {
        "decorator" | "parameters" | "varargslist" | "typedargslist" => true,
        "funcdef" => exempt_function(ancestor),
        "classdef" => test_class(&definition_name(ancestor)),
        "expr_stmt" => constant_value(visit, index),
        _ => false,
    })
}

fn definition_name(definition: &SyntaxNode) -> String {
    definition.children.get(1).map(text).unwrap_or_default()
}

fn exempt_function(function: &SyntaxNode) -> bool {
    let name = definition_name(function);
    name == "__hash__" || test_function(&name)
}

fn test_function(name: &str) -> bool {
    name.strip_prefix("test")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('_') || rest.starts_with(char::is_uppercase))
}

fn test_class(name: &str) -> bool {
    let prefixed = name
        .strip_prefix("Test")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(|c: char| !c.is_lowercase()));
    prefixed || ["Test", "Tests", "TestCase"].iter().any(|suffix| name.ends_with(suffix))
}

/// Whether the number is in the value of `NAME = ...` or `NAME: T = ...` that is a class attribute
/// (any name), or a module-level constant whose name is written in capitals.
fn constant_value(visit: &Visit<'_>, index: usize) -> bool {
    let statement = visit.ancestors[index];
    let below = visit.ancestors.get(index + 1).copied().unwrap_or(visit.node);
    let Some(target) = statement.children.first() else {
        return false;
    };
    if std::ptr::eq(below, target) {
        return false;
    }
    let owner = visit.ancestors[..index]
        .iter()
        .rev()
        .find(|node| node.kind == "funcdef" || node.kind == "classdef");
    match owner {
        Some(node) => node.kind == "classdef",
        None => bare_name(target).is_some_and(|name| capitals(&name)),
    }
}

fn capitals(name: &str) -> bool {
    name.chars().any(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn ignored(literal: &str, negative: bool) -> bool {
    let Some(magnitude) = value(literal) else {
        return false;
    };
    let signed = if negative { -magnitude } else { magnitude };
    IGNORED.iter().any(|allowed| (signed - allowed).abs() < f64::EPSILON)
}

const HEX_RADIX: u32 = 16;
const OCTAL_RADIX: u32 = 8;

/// The value of a Python number literal, `None` for an imaginary number or one too large to know.
fn value(literal: &str) -> Option<f64> {
    let digits = literal.replace('_', "").to_ascii_lowercase();
    if digits.ends_with('j') {
        return None;
    }
    for (prefix, radix) in [("0x", HEX_RADIX), ("0o", OCTAL_RADIX), ("0b", 2)] {
        if let Some(rest) = digits.strip_prefix(prefix) {
            let whole = u32::from_str_radix(rest, radix).ok()?;
            return Some(f64::from(whole));
        }
    }
    digits.parse().ok()
}
