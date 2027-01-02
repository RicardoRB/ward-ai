//! Integer arithmetic whose result is widened too late: an `int` division cast to `double` or
//! `float`, an `int` multiplication cast to or stored in a `long`, and the average `(a + b) / 2`
//! of two `int`s. It reports nothing when the type of an operand is unknown.
use crate::domain::checks::finder_checks::TypedFind;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const BINARY_PARTS: usize = 3;
const CAST_PARTS: usize = 4;
const RIGHT: usize = 2;
const DECLARATION_DEPTH: usize = 4;
const INTEGRAL: [&str; 4] = ["int", "short", "byte", "char"];
const FLOATING: [&str; 2] = ["double", "float"];

/// What the check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// `(double) (a / b)` with integral operands.
    DivisionCastToFloating,
    /// `(long) (a * b)` or `long x = a * b` with `int` operands.
    MultiplicationWidened,
    /// `(a + b) / 2` with `int` operands that are not literals.
    Average,
}

impl Mode {
    /// The mode written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "division-cast-to-floating" => Some(Self::DivisionCastToFloating),
            "multiplication-widened" => Some(Self::MultiplicationWidened),
            "average" => Some(Self::Average),
            _ => None,
        }
    }
}

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// The finder of the `integer-arithmetic` check.
pub fn integer_arithmetic(mode: Mode) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter(|visit| reported(mode, visit, types))
            .map(|visit| visit.node.span)
            .collect()
    })
}

fn reported(mode: Mode, visit: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let node = visit.node;
    match mode {
        Mode::DivisionCastToFloating => {
            cast_to(node, &FLOATING).is_some_and(|operand| integral(operand, "'/'", types))
        }
        Mode::MultiplicationWidened => {
            cast_to(node, &["long"]).is_some_and(|operand| integral(operand, "'*'", types))
                || stored_in_long(visit, types)
        }
        Mode::Average => average(node, types),
    }
}

/// The operand of a cast to one of the given primitive types, without parentheses.
fn cast_to<'a>(node: &'a SyntaxNode, targets: &[&str]) -> Option<&'a SyntaxNode> {
    let parts = &node.children;
    let cast = parts.len() == CAST_PARTS
        && parts[0].kind == "'('"
        && parts[1].kind == "typeType"
        && targets.contains(&text(&parts[1]).as_str());
    cast.then(|| unwrap(&parts[3]))
}

/// Whether the product is the initializer of a `long` variable.
fn stored_in_long(visit: &Visit<'_>, types: &UnitTypeFacts) -> bool {
    let up = &visit.ancestors;
    up.len() > DECLARATION_DEPTH
        && up[up.len() - 1].kind == "variableInitializer"
        && integral(visit.node, "'*'", types)
        && up[up.len() - DECLARATION_DEPTH]
            .children
            .iter()
            .any(|child| child.kind == "typeType" && text(child) == "long")
}

fn average(node: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let parts = &node.children;
    if parts.len() != BINARY_PARTS || parts[1].kind != "'/'" || text(&parts[RIGHT]) != "2" {
        return false;
    }
    let sum = unwrap(&parts[0]);
    integral(sum, "'+'", types) && not_literal(sum)
}

fn not_literal(sum: &SyntaxNode) -> bool {
    sum.children
        .iter()
        .filter(|child| child.kind == EXPRESSION)
        .all(|child| !text(child).starts_with(|c: char| c.is_ascii_digit()))
}

/// Whether `node` is `left operator right` over two integral operands.
fn integral(node: &SyntaxNode, operator: &str, types: &UnitTypeFacts) -> bool {
    let parts = &node.children;
    parts.len() == BINARY_PARTS
        && parts[1].kind == operator
        && INTEGRAL.contains(&primitive(&parts[0], types))
        && INTEGRAL.contains(&primitive(&parts[RIGHT], types))
}

fn primitive<'a>(operand: &SyntaxNode, types: &'a UnitTypeFacts) -> &'a str {
    types
        .type_of(&operand.span)
        .filter(|ty| ty.primitive && ty.array_depth == 0)
        .map_or("", |ty| ty.name.as_str())
}

/// Removes the parentheses around an expression.
fn unwrap(node: &SyntaxNode) -> &SyntaxNode {
    let inner = match node.children.as_slice() {
        [only] if only.kind == "primary" => match only.children.as_slice() {
            [open, inner, close] if open.kind == "'('" && close.kind == "')'" => Some(inner),
            _ => None,
        },
        _ => None,
    };
    inner.map_or(node, unwrap)
}
