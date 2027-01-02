//! `comparison-contract`: a `compareTo` or `compare` whose constant results break the contract,
//! never returning zero or, for a comparator, returning only one sign.
use crate::domain::checks::jnodes::{holder_modifiers, kid, members_of, name, parameter_types};
use crate::domain::checks::members::METHOD;
use crate::domain::checks::finder_checks::{TypedFind, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{ConstantValue, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// The most decimal digits a number can have and still fit in an `int`.
const MAX_INT_DIGITS: usize = 9;

const COMPARABLE: &str = "java.lang.Comparable";
const COMPARATOR: &str = "java.util.Comparator";
const CONDITIONAL_PARTS: usize = 5;
const TRUE_BRANCH: usize = 2;
const FALSE_BRANCH: usize = 4;
const BINARY_PARTS: usize = 3;
const ORDERING: [&str; 4] = ["'<'", "'<='", "'>'", "'>='"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Outcome {
    Negative,
    Zero,
    Positive,
    NonConstant,
}

/// What `comparison-contract` reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(
        &["classDeclaration", "enumDeclaration", "recordDeclaration", "expression"],
        &[FactKind::Members, FactKind::Type, FactKind::Constant],
    )
}

/// The finder of `comparison-contract`.
pub fn comparison_contract() -> TypedFind {
    Box::new(|root, types| {
        let mut found = Vec::new();
        let kinds = ["classDeclaration", "enumDeclaration", "recordDeclaration"];
        for visit in visits(root, &|kind| kinds.contains(&kind)) {
            let ancestors: BTreeSet<&str> = types
                .members_of(&visit.node.span)
                .map(|m| m.ancestors.iter().map(|a| a.name.as_str()).collect())
                .unwrap_or_default();
            for member in members_of(visit.node) {
                if member.node.kind != METHOD {
                    continue;
                }
                let comparable = ancestors.contains(COMPARABLE) && signature(&member, "compareTo", 1);
                let comparator = ancestors.contains(COMPARATOR) && signature(&member, "compare", 2);
                if comparable || comparator {
                    found.extend(judge(member.holder, member.node, comparator, types));
                }
            }
        }
        found
    })
}

fn signature(member: &crate::domain::checks::jnodes::Member<'_>, method: &str, parameters: usize) -> bool {
    name(member.node) == method
        && parameter_types(member.node).len() == parameters
        && kid(member.node, "typeTypeOrVoid").map(text).as_deref() == Some("int")
        && holder_modifiers(member.holder).iter().any(|m| m == "public")
}

fn judge(
    declaration: &SyntaxNode,
    method: &SyntaxNode,
    comparator: bool,
    types: &UnitTypeFacts,
) -> Option<Span> {
    let body = kid(method, "methodBody")?;
    let nested = all_descendants(body)
        .iter()
        .any(|n| matches!(n.kind.as_str(), "lambdaExpression" | "classBody"));
    if nested {
        return None;
    }
    let seen = returned(body, types);
    if seen.is_empty() || seen.contains(&Outcome::NonConstant) {
        return None;
    }
    if !seen.contains(&Outcome::Zero) {
        return Some(replaceable(body, types).unwrap_or(declaration.span));
    }
    let asymmetric = seen.contains(&Outcome::Negative) != seen.contains(&Outcome::Positive);
    (comparator && asymmetric).then_some(declaration.span)
}

fn returned(body: &SyntaxNode, types: &UnitTypeFacts) -> BTreeSet<Outcome> {
    let mut seen = BTreeSet::new();
    for visit in visits(body, &|kind| kind == "statement") {
        let parts = &visit.node.children;
        if parts.first().is_some_and(|p| p.kind == "'return'") && parts.len() >= 2 {
            collect(&parts[1], types, &mut seen);
        }
    }
    seen
}

fn collect(expression: &SyntaxNode, types: &UnitTypeFacts, seen: &mut BTreeSet<Outcome>) {
    let parts = &expression.children;
    if parts.len() == CONDITIONAL_PARTS && parts[1].kind == "'?'" {
        collect(&parts[TRUE_BRANCH], types, seen);
        collect(&parts[FALSE_BRANCH], types, seen);
    } else {
        seen.insert(classify(expression, types));
    }
}

fn classify(expression: &SyntaxNode, types: &UnitTypeFacts) -> Outcome {
    let written = text(expression);
    let digits = written.strip_prefix('-').unwrap_or(&written);
    if (1..=MAX_INT_DIGITS).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit()) {
        return written.parse().map_or(Outcome::NonConstant, sign);
    }
    match types.constant(&expression.span) {
        Some(ConstantValue::Long(value)) => sign(*value),
        _ => Outcome::NonConstant,
    }
}

fn sign(value: i64) -> Outcome {
    match value.cmp(&0) {
        std::cmp::Ordering::Less => Outcome::Negative,
        std::cmp::Ordering::Equal => Outcome::Zero,
        std::cmp::Ordering::Greater => Outcome::Positive,
    }
}

fn replaceable(body: &SyntaxNode, types: &UnitTypeFacts) -> Option<Span> {
    let statements: Vec<&SyntaxNode> = all_descendants(body)
        .into_iter()
        .filter(|n| n.kind == "blockStatement")
        .collect();
    let [only] = statements.as_slice() else {
        return None;
    };
    let statement = all_descendants(only).into_iter().find(|n| n.kind == "statement")?;
    let conditional = statement.children.get(1)?;
    ordered_primitives(conditional, types).then_some(conditional.span)
}

fn ordered_primitives(conditional: &SyntaxNode, types: &UnitTypeFacts) -> bool {
    let parts = &conditional.children;
    if parts.len() != CONDITIONAL_PARTS {
        return false;
    }
    let condition = &parts[0].children;
    let when_true = classify(&parts[TRUE_BRANCH], types);
    let when_false = classify(&parts[FALSE_BRANCH], types);
    condition.len() == BINARY_PARTS
        && ORDERING.contains(&condition[1].kind.as_str())
        && matches!(
            (when_true, when_false),
            (Outcome::Negative, Outcome::Positive) | (Outcome::Positive, Outcome::Negative)
        )
        && types
            .type_of(&condition[0].span)
            .is_some_and(|t| t.primitive && matches!(t.name.as_str(), "int" | "long"))
}
