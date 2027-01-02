//! A class with high complexity, high access to the data of other classes, and low tight class
//! cohesion, as PMD's god class does: WMC at least 47, ATFD above 5, and TCC below one third. A
//! foreign access needs the type of its receiver, so an unknown receiver counts as nothing.
use crate::domain::checks::metrics::class_metrics::{cohesion, identifiers, weighted_methods};
use crate::domain::checks::jnodes::members_of;
use crate::domain::checks::jnodes::name;
use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const ACCESS_PARTS: usize = 3;
const WMC_VERY_HIGH: usize = 47;
const FEW_ATFD: usize = 5;
const TCC_LIMIT: f64 = 1.0 / 3.0;
const PERCENT: f64 = 100.0;

/// What the check reads.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// The finder of the `god-class` check; `{value}` is the metrics.
pub fn god_class() -> TypedHitFind {
    Box::new(|root, types| {
        visits(root, &|kind| kind == "classDeclaration")
            .iter()
            .filter_map(|visit| {
                let class = visit.node;
                let wmc = weighted_methods(class);
                let atfd = foreign_accesses(class, types);
                let tcc = cohesion(class);
                if wmc < WMC_VERY_HIGH || atfd <= FEW_ATFD || tcc >= TCC_LIMIT {
                    return None;
                }
                let metrics = format!("WMC {wmc}, ATFD {atfd}, TCC {}%", (tcc * PERCENT).round());
                Some(Hit::with(class.span, metrics))
            })
            .collect()
    })
}

/// The accesses to fields, and to getters and setters, of objects of other classes.
fn foreign_accesses(class: &SyntaxNode, types: &UnitTypeFacts) -> usize {
    let own = name(class);
    members_of(class)
        .iter()
        .flat_map(|member| visits(member.holder, &|kind| kind == EXPRESSION))
        .filter(|visit| is_foreign_access(visit.node, &own, types))
        .count()
}

fn is_foreign_access(expression: &SyntaxNode, own: &str, types: &UnitTypeFacts) -> bool {
    let parts = &expression.children;
    if parts.len() < ACCESS_PARTS || parts[0].kind != EXPRESSION || text(&parts[1]) != "." {
        return false;
    }
    let receiver = &parts[0];
    if matches!(text(receiver).as_str(), "this" | "super") {
        return false;
    }
    let foreign = types.type_of(&receiver.span).is_some_and(|ty| {
        // An array's length is no data of the class of its elements.
        !(ty.array_depth > 0 && is_array_length(&parts[2])) && ty.name.rsplit('.').next().unwrap_or(&ty.name) != own
    });
    foreign && is_data_access(&parts[2])
}

fn is_array_length(member: &SyntaxNode) -> bool {
    member.kind == "identifier" && text(member) == "length"
}

fn is_data_access(member: &SyntaxNode) -> bool {
    if member.kind == "identifier" {
        return true;
    }
    if member.kind != "methodCall" {
        return false;
    }
    let called = identifiers(member).into_iter().next().unwrap_or_default();
    ["get", "is", "set"].iter().any(|p| called.starts_with(p))
}
