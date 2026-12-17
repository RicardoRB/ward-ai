//! The finders that read expressions and statements: nesting, boolean simplifications, string
//! identity and `if` statements that can be merged.
use super::{Options, child, has_token, operand};
use crate::domain::checks::kotlin::support::{expression, statements};
use ward_analysis_api::domain::ir::{Certainty, SyntaxNode};
use ward_analysis_engine::domain::check::{Visit, leaf_text, text, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const IF: &str = "ifExpression";
const BODY: &str = "controlStructureBody";
const BOUNDARIES: [&str; 2] = ["functionDeclaration", "classBody"];

/// An `if` nested in more `if`s than the limit allows; an `else if` is not nested.
#[must_use]
pub fn nested_if_depth(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    nested(root, options, IF)
}

/// A `for` loop nested in more `for` loops than the limit allows.
#[must_use]
pub fn nested_for_depth(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    nested(root, options, "forExpression")
}

/// A `try` nested in more `try` expressions than the limit allows.
#[must_use]
pub fn nested_try_depth(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    nested(root, options, "tryExpression")
}

fn nested(root: &SyntaxNode, options: &Options, kind: &str) -> Vec<RuleMatch> {
    visits(root, &|k| k == kind)
        .into_iter()
        .filter_map(|visit| {
            let depth = depth_of(&visit, kind);
            (depth > options.max).then(|| RuleMatch::at(visit.node.span, options.say(&depth.to_string())))
        })
        .collect()
}

/// The ancestors of `kind` of the visit inside its function or class, without the ones it follows
/// through an `else`.
fn depth_of(visit: &Visit, kind: &str) -> usize {
    let chain = visit.chain();
    let mut depth = 0;
    for at in (0..chain.len() - 1).rev() {
        let outer = chain[at];
        if BOUNDARIES.contains(&outer.kind.as_str()) {
            break;
        }
        if outer.kind == kind && !in_else(outer, chain[at + 1]) {
            depth += 1;
        }
    }
    depth
}

fn in_else(outer: &SyntaxNode, below: &SyntaxNode) -> bool {
    outer.kind == IF
        && outer
            .children
            .windows(2)
            .any(|pair| leaf_text(&pair[0]) == "else" && std::ptr::eq(&pair[1], below))
}

/// An `if` without `else` whose only statement is another `if` without `else`.
#[must_use]
pub fn collapsible_if(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == IF)
        .into_iter()
        .map(|visit| visit.node)
        .filter(|outer| !has_token(outer, "else"))
        .filter(|outer| sole_inner_if(outer).is_some_and(|inner| !has_token(inner, "else")))
        .map(|outer| RuleMatch::at(outer.span, options.say("")))
        .collect()
}

fn sole_inner_if(outer: &SyntaxNode) -> Option<&SyntaxNode> {
    let body = child(outer, BODY)?;
    let Some(block) = child(body, "block") else {
        return expression(body, IF);
    };
    let list = statements(child(block, "statements")?);
    match list.as_slice() {
        [only] => expression(only, IF),
        _ => None,
    }
}

/// A comparison with `true` or `false`, a `&&` or `||` with one, or a negated one. Comparing a
/// `Boolean?` that a `?.` step gives is not redundant and is left alone; any other comparison is
/// reported with low certainty.
#[must_use]
pub fn simplify_boolean_expression(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let wanted = |kind: &str| {
        matches!(kind, "equalityComparison" | "conjunction" | "disjunction" | "prefixUnaryExpression")
    };
    visits(root, &wanted)
        .into_iter()
        .filter_map(|visit| {
            let certainty = redundancy(visit.node)?;
            Some(RuleMatch::at(visit.node.span, options.say("")).with_certainty(certainty))
        })
        .collect()
}

fn is_boolean(node: &SyntaxNode) -> bool {
    node.kind == "literalConstant" && matches!(text(node).as_str(), "true" | "false")
}

/// A chain with a `?.` step: its value is a nullable `Boolean`, so comparing it with a literal is
/// what turns `null` into a `Boolean`.
fn is_safe_call(node: &SyntaxNode) -> bool {
    node.children.iter().any(|c| c.kind == "postfixUnaryOperation" && text(c).starts_with("?."))
}

fn redundancy(node: &SyntaxNode) -> Option<Certainty> {
    let literal = node.children.iter().map(operand).any(is_boolean);
    match node.kind.as_str() {
        "equalityComparison" => {
            let operator = child(node, "equalityOperation").map(text)?;
            let nullable = node.children.iter().map(operand).any(is_safe_call);
            (literal && !nullable && matches!(operator.as_str(), "==" | "!=")).then_some(Certainty::Low)
        }
        "prefixUnaryExpression" => {
            let negated = child(node, "prefixUnaryOperation").is_some_and(|op| text(op) == "!");
            (literal && negated).then_some(Certainty::High)
        }
        _ => (literal && node.children.len() > 1).then_some(Certainty::High),
    }
}

/// An `if` with an `else` that returns `true` in one branch and `false` in the other.
#[must_use]
pub fn simplify_boolean_return(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == IF)
        .into_iter()
        .map(|visit| visit.node)
        .filter(|node| has_token(node, "else"))
        .filter(|node| returns_opposites(node))
        .map(|node| RuleMatch::at(node.span, options.say("")))
        .collect()
}

fn returns_opposites(node: &SyntaxNode) -> bool {
    let bodies: Vec<_> = node.children.iter().filter(|c| c.kind == BODY).map(returned).collect();
    matches!(bodies.as_slice(), [Some(first), Some(second)] if first != second)
}

fn returned(body: &SyntaxNode) -> Option<bool> {
    let written: String = text(body).split_whitespace().collect();
    let inner = written.strip_prefix('{').and_then(|t| t.strip_suffix('}')).unwrap_or(&written);
    match inner {
        "returntrue" => Some(true),
        "returnfalse" => Some(false),
        _ => None,
    }
}

/// `===` or `!==` with a string literal as an operand.
#[must_use]
pub fn string_literal_equality(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    visits(root, &|kind| kind == "equalityComparison")
        .into_iter()
        .map(|visit| visit.node)
        .filter(|node| child(node, "equalityOperation").is_some_and(|op| matches!(text(op).as_str(), "===" | "!==")))
        .filter(|node| node.children.iter().map(operand).any(|c| c.kind == "literalConstant" && child(c, "stringLiteral").is_some()))
        .map(|node| RuleMatch::at(node.span, options.say("")))
        .collect()
}
