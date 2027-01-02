//! A comparison of two values whose declared types cannot share a value although javac accepts it:
//! an interface type against a final class that does not implement it, or two interface types
//! where neither extends the other and no concrete class of the project implements both. It
//! reports nothing when a type, shape or its ancestors are unknown. Two interfaces compared with `equals` in a comparison that a test asserts to be
//! false are not reported.
use crate::domain::checks::asserted_false::asserted_false;
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeKind, TypeRef, TypeShape, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const BINARY: usize = 3;

/// How the two values are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    /// `a.equals(b)`.
    Equals,
    /// `a == b` or `a != b`.
    Pointer,
}

/// Which unrelated pair of types is reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pair {
    /// A final class and an interface it does not implement.
    ClassAndInterface,
    /// Two interfaces, neither extending the other.
    Interfaces,
}

impl Comparison {
    /// The comparison written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "equals" => Some(Self::Equals),
            "pointer" => Some(Self::Pointer),
            _ => None,
        }
    }
}

impl Pair {
    /// The pair written in a rule body.
    #[must_use]
    pub fn named(written: &str) -> Option<Self> {
        match written {
            "class-and-interface" => Some(Self::ClassAndInterface),
            "interfaces" => Some(Self::Interfaces),
            _ => None,
        }
    }
}

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &[EXPRESSION],
        &[FactKind::Type, FactKind::Shape, FactKind::Members],
    )
}

/// The finder of the `related-types` check.
pub fn related_types(comparison: Comparison, pair: Pair) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == EXPRESSION)
            .iter()
            .filter(|visit| !(comparison == Comparison::Equals && pair == Pair::Interfaces && asserted_false(visit)))
            .map(|visit| visit.node)
            .filter(|node| {
                let operands = match comparison {
                    Comparison::Equals => equals_operands(node),
                    Comparison::Pointer => pointer_operands(node),
                };
                operands.is_some_and(|(left, right)| unrelated(pair, left, right, types))
            })
            .map(|node| node.span)
            .collect()
    })
}

fn equals_operands(call: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let parts = &call.children;
    let invoked = parts.iter().find(|part| part.kind == "methodCall")?;
    let first = parts.first().filter(|part| part.kind == EXPRESSION)?;
    let named = invoked
        .children
        .iter()
        .any(|c| c.kind == "identifier" && text(c) == "equals");
    let list = descendants(invoked, "expressionList").into_iter().next()?;
    let arguments: Vec<&SyntaxNode> = list
        .children
        .iter()
        .filter(|c| c.kind == EXPRESSION)
        .collect();
    match arguments.as_slice() {
        [only] if named => Some((first, only)),
        _ => None,
    }
}

fn pointer_operands(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    let parts = &node.children;
    let binary = parts.len() == BINARY
        && parts[0].kind == EXPRESSION
        && parts[2].kind == EXPRESSION
        && matches!(text(&parts[1]).as_str(), "==" | "!=");
    binary.then(|| (&parts[0], &parts[2]))
}

/// The declared type of an operand with its shape and, when known, the names above it.
struct Operand {
    name: String,
    shape: TypeShape,
    above: Option<BTreeSet<String>>,
    /// For an interface, those that a known concrete class implements beside it.
    beside: BTreeSet<String>,
}

impl Operand {
    fn is_interface(&self) -> bool {
        self.shape.kind == TypeKind::Interface
    }

    fn is_final_class(&self) -> bool {
        !self.is_interface()
            && (self.shape.is_final || matches!(self.shape.kind, TypeKind::Enum | TypeKind::Record))
    }

    fn extends_or_implements(&self, other: &Self) -> bool {
        self.above
            .as_ref()
            .is_none_or(|names| names.contains(&other.name))
    }
}

fn operand(node: &SyntaxNode, types: &UnitTypeFacts) -> Option<Operand> {
    let ty = types
        .type_of(&node.span)
        .filter(|known| !known.primitive && known.array_depth == 0)?;
    let shape = types.shape_of(&node.span)?.clone();
    let above = types.members_of(&node.span).map(|members| {
        members
            .ancestors
            .iter()
            .map(|a: &TypeRef| a.name.clone())
            .collect()
    });
    Some(Operand {
        name: ty.name.clone(),
        shape,
        above,
        beside: types
            .members_of(&node.span)
            .map(|members| members.co_implemented.iter().cloned().collect())
            .unwrap_or_default(),
    })
}

fn unrelated(pair: Pair, left: &SyntaxNode, right: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let (Some(first), Some(second)) = (operand(left, types), operand(right, types)) else {
        return false;
    };
    if first.name == second.name {
        return false;
    }
    match pair {
        Pair::Interfaces => interfaces(&first, &second),
        Pair::ClassAndInterface => {
            class_and_interface(&first, &second) || class_and_interface(&second, &first)
        }
    }
}

fn interfaces(left: &Operand, right: &Operand) -> bool {
    left.is_interface()
        && right.is_interface()
        && left.above.is_some()
        && right.above.is_some()
        && !left.extends_or_implements(right)
        && !right.extends_or_implements(left)
        && !left.beside.contains(&right.name)
}

fn class_and_interface(final_class: &Operand, other: &Operand) -> bool {
    final_class.is_final_class()
        && other.is_interface()
        && final_class.above.is_some()
        && !final_class.extends_or_implements(other)
}
