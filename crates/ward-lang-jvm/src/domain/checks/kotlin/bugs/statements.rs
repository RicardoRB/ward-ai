//! The potential-bug checks that read the tree alone: empty ranges, statements after a jump,
//! unused unary operators and catch clauses that only rethrow.
use super::nodes;
use crate::domain::checks::kotlin::support::{STATEMENTS, expression, statements};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, spaced_text, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The groups of `LITERALS`: the low bound, the operator and the high bound.
const LOW_GROUP: usize = 1;
const OPERATOR_GROUP: usize = 2;
const HIGH_GROUP: usize = 3;

const RANGE: &str = "rangeExpression";
const INFIX: &str = "infixFunctionCall";
const JUMP: &str = "jumpExpression";
const PREFIX: &str = "prefixUnaryExpression";
const CATCH: &str = "catchBlock";
const HEADER: &str = r"^catch\s*\(\s*(\w+)\s*:\s*([^)]*?)\s*\)";
const THROWABLE: &str = "Throwable";
const EXCEPTION: &str = "Exception";
const ERROR: &str = "Error";
const RUNTIME: &str = "RuntimeException";
const ILLEGAL_STATE: &str = "IllegalStateException";
const ILLEGAL_ARGUMENT: &str = "IllegalArgumentException";
const CANCELLATION: &str = "CancellationException";
const IO: &str = "IOException";

static LITERALS: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new(r"^(-?\d+)L?(\.\.|until|downTo)(-?\d+)L?$").ok());
static RETHROW: LazyLock<Option<JavaRegex>> =
    LazyLock::new(|| JavaRegex::new(&format!(r"{HEADER}\s*\{{\s*throw\s*\1\s*\}}$")).ok());
static CAUGHT: LazyLock<Option<JavaRegex>> = LazyLock::new(|| JavaRegex::new(HEADER).ok());
static CLASS: LazyLock<Option<JavaRegex>> = LazyLock::new(|| {
    JavaRegex::new(
        r"\bclass\s+(\w+)(?:\s*<[^>]*>)?(?:\s*\((?:[^()]|\([^()]*\))*\))?\s*:\s*([\w.]+)",
    )
    .ok()
});

/// The parent of each exception of the common JVM and coroutine hierarchy, by simple name.
const PARENTS: [(&str, &str); 24] = [
    (EXCEPTION, THROWABLE),
    (ERROR, THROWABLE),
    ("OutOfMemoryError", ERROR),
    ("StackOverflowError", ERROR),
    ("AssertionError", ERROR),
    (RUNTIME, EXCEPTION),
    (ILLEGAL_STATE, RUNTIME),
    (ILLEGAL_ARGUMENT, RUNTIME),
    (CANCELLATION, ILLEGAL_STATE),
    ("TimeoutCancellationException", CANCELLATION),
    ("NumberFormatException", ILLEGAL_ARGUMENT),
    ("UnsupportedOperationException", RUNTIME),
    ("IndexOutOfBoundsException", RUNTIME),
    ("NullPointerException", RUNTIME),
    ("ClassCastException", RUNTIME),
    ("ArithmeticException", RUNTIME),
    ("NoSuchElementException", RUNTIME),
    ("ConcurrentModificationException", RUNTIME),
    (IO, EXCEPTION),
    ("FileNotFoundException", IO),
    ("EOFException", IO),
    ("InterruptedException", EXCEPTION),
    ("TimeoutException", EXCEPTION),
    ("ExecutionException", EXCEPTION),
];

/// Reports a Kotlin range of two integer literals that is always empty: `10..1`, `5 until 1` or
/// `1 downTo 5`. The text of a node has no whitespace, since it joins the tokens.
pub struct InvalidRangeCheck {
    /// The message reported at the range.
    pub message: String,
}

impl RuleCheck for InvalidRangeCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let Some(literals) = LITERALS.as_ref() else {
            return Vec::new();
        };
        visits(root, &|kind| kind == RANGE || kind == INFIX)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|node| {
                literals.whole_captures(&text(node)).is_some_and(|groups| {
                    is_empty(&node.kind, groups.text(LOW_GROUP), groups.text(OPERATOR_GROUP), groups.text(HIGH_GROUP))
                })
            })
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// A `..` is a range node and the named operators are infix calls; no node is both.
fn is_empty(kind: &str, low: &str, operator: &str, high: &str) -> bool {
    let own_kind = (kind == RANGE) == (operator == "..");
    let order = compare_integers(low, high);
    let wanted = if operator == "downTo" {
        Ordering::Less
    } else {
        Ordering::Greater
    };
    own_kind && order == wanted
}

/// Compares two decimal integers of any length, each an optional `-` and digits.
fn compare_integers(left: &str, right: &str) -> Ordering {
    let (left_negative, left_digits) = split_sign(left);
    let (right_negative, right_digits) = split_sign(right);
    match (left_negative, right_negative) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => compare_magnitudes(left_digits, right_digits),
        (true, true) => compare_magnitudes(right_digits, left_digits),
    }
}

/// Whether the number is below zero, and its digits without leading zeros; `-0` is not negative.
fn split_sign(number: &str) -> (bool, &str) {
    let (negative, digits) = number
        .strip_prefix('-')
        .map_or((false, number), |rest| (true, rest));
    let digits = digits.trim_start_matches('0');
    (negative && !digits.is_empty(), digits)
}

fn compare_magnitudes(left: &str, right: &str) -> Ordering {
    left.len().cmp(&right.len()).then_with(|| left.cmp(right))
}

/// Reports the first Kotlin statement that follows a `return`, `throw`, `break` or `continue`
/// statement of the same block: it can never run.
pub struct UnreachableStatementCheck {
    /// The message reported at the unreachable statement.
    pub message: String,
}

impl RuleCheck for UnreachableStatementCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        nodes(root, STATEMENTS)
            .into_iter()
            .filter_map(|list| {
                statements(list)
                    .windows(2)
                    .find(|pair| expression(pair[0], JUMP).is_some())
                    .map(|pair| RuleMatch::at(pair[1].span, self.message.clone()))
            })
            .collect()
    }
}

/// Reports a Kotlin statement that is only a unary plus or minus and is followed by another
/// statement, such as the `+ 3` that starts a new line after `val sum = 1 + 2`: its value is
/// unused. The last statement of a block is skipped, because a lambda returns it, and so is a sign
/// before a string literal, which is the `unaryPlus` of an HTML builder.
pub struct UnusedUnaryOperatorCheck {
    /// The message reported at the statement.
    pub message: String,
}

impl RuleCheck for UnusedUnaryOperatorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        for list in nodes(root, STATEMENTS) {
            let statements = statements(list);
            let leading = statements.len().saturating_sub(1);
            for statement in &statements[..leading] {
                if is_signed_operand(statement) {
                    matches.push(RuleMatch::at(statement.span, self.message.clone()));
                }
            }
        }
        matches
    }
}

fn is_signed_operand(statement: &SyntaxNode) -> bool {
    expression(statement, PREFIX).is_some_and(|prefix| {
        let text = text(prefix);
        (text.starts_with('+') || text.starts_with('-'))
            && !text.starts_with("++")
            && !text.starts_with("--")
            && !text[1..].trim_start().starts_with('"')
    })
}

/// Reports a `catch` clause that only rethrows the caught exception, like detekt
/// `RethrowCaughtException`, unless a later clause of the same `try` catches its type: the rethrow
/// then lets the exception escape the broader clause. Types are compared by name, with the common
/// JVM and coroutine hierarchy; a type that is not in it is taken to derive from `Exception`. A
/// class declared in the same file uses its declared superclass (the first supertype of its
/// header) before that hierarchy.
pub struct RethrowCatchCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for RethrowCatchCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let local = local_classes(root);
        let mut found = Vec::new();
        for try_node in nodes(root, "tryExpression") {
            let clauses: Vec<&SyntaxNode> = try_node
                .children
                .iter()
                .filter(|c| c.kind == CATCH)
                .collect();
            for (index, clause) in clauses.iter().enumerate() {
                let reported = rethrown_type(clause)
                    .is_some_and(|ty| !caught_later(&ty, &clauses[index + 1..], &local));
                if reported {
                    found.push(RuleMatch::at(clause.span, self.message.clone()));
                }
            }
        }
        found
    }
}

fn rethrown_type(clause: &SyntaxNode) -> Option<String> {
    let groups = RETHROW.as_ref()?.whole_captures(&text(clause))?;
    Some(simple_name(groups.text(2)).to_owned())
}

fn local_classes(root: &SyntaxNode) -> HashMap<String, String> {
    let Some(class) = CLASS.as_ref() else {
        return HashMap::new();
    };
    nodes(root, "classDeclaration")
        .into_iter()
        .filter_map(|declaration| class.captures(&spaced_text(declaration)))
        .map(|header| {
            (
                header.text(1).to_owned(),
                simple_name(header.text(2)).to_owned(),
            )
        })
        .collect()
}

fn caught_later(ty: &str, later: &[&SyntaxNode], local: &HashMap<String, String>) -> bool {
    let Some(caught) = CAUGHT.as_ref() else {
        return false;
    };
    let ancestors = ancestors(ty, local);
    later.iter().any(|clause| {
        caught
            .captures(&text(clause))
            .is_some_and(|groups| ancestors.iter().any(|a| a == simple_name(groups.text(2))))
    })
}

fn ancestors(ty: &str, local: &HashMap<String, String>) -> Vec<String> {
    let mut chain = vec![ty.to_owned()];
    let mut current = ty.to_owned();
    while current != THROWABLE {
        current = local
            .get(&current)
            .cloned()
            .unwrap_or_else(|| parent_of(&current).to_owned());
        if chain.contains(&current) {
            break;
        }
        chain.push(current.clone());
    }
    chain
}

/// The parent of an exception in the known hierarchy, `Exception` for any other type.
fn parent_of(name: &str) -> &'static str {
    PARENTS
        .iter()
        .find(|(child, _)| *child == name)
        .map_or(EXCEPTION, |(_, parent)| parent)
}

fn simple_name(ty: &str) -> &str {
    ty.rsplit_once('.').map_or(ty, |(_, name)| name)
}
