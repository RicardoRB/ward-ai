//! A class that reveals its data through public fields and accessors and has little
//! functionality, as PMD's data class does: its weight of class (WOC, over the non-private
//! methods) is below one third and its public fields and accessors (NOPA + NOAM) and its
//! complexity (WMC) pass PMD's levels.
use crate::domain::checks::metrics::class_metrics::{is_accessor, weighted_methods};
use crate::domain::checks::jnodes::{Member, field_names, holder_modifiers, members_of};
use crate::domain::checks::members::{FIELD, METHOD};
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
use ward_analysis_engine::domain::check::visits;

const WOC_LIMIT: f64 = 1.0 / 3.0;
const FEW_REVEALED: usize = 3;
const MANY_REVEALED: usize = 5;
const WMC_HIGH: usize = 31;
const WMC_VERY_HIGH: usize = 47;
const PERCENT: f64 = 100.0;

/// The finder of the `data-class` check; `{value}` is the metrics.
pub fn data_class() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|kind| kind == "classDeclaration")
            .iter()
            .filter_map(|visit| {
                let members = members_of(visit.node);
                let wmc = weighted_methods(visit.node);
                let revealed = public_fields(&members) + accessors(&members);
                let woc = weight_of_class(&members);
                if woc >= WOC_LIMIT || !reveals_data_and_lacks_complexity(revealed, wmc) {
                    return None;
                }
                let metrics = format!(
                    "WMC {wmc}, WOC {}%, NOPA+NOAM {revealed}",
                    (woc * PERCENT).round()
                );
                Some(Hit::with(visit.node.span, metrics))
            })
            .collect()
    })
}

fn reveals_data_and_lacks_complexity(revealed: usize, wmc: usize) -> bool {
    revealed > FEW_REVEALED && (wmc < WMC_HIGH || (revealed > MANY_REVEALED && wmc < WMC_VERY_HIGH))
}

fn has(member: &Member<'_>, word: &str) -> bool {
    holder_modifiers(member.holder).iter().any(|m| m == word)
}

/// The share of the non-private methods that do more than a getter or setter.
fn weight_of_class(members: &[Member<'_>]) -> f64 {
    let visible: Vec<&Member<'_>> = members
        .iter()
        .filter(|m| m.node.kind == METHOD && !has(m, "private"))
        .collect();
    if visible.is_empty() {
        return 0.0;
    }
    let functional = visible.iter().filter(|m| !is_accessor(m.node)).count();
    functional as f64 / visible.len() as f64
}

/// PMD's NOAM counts every getter and setter, whatever its visibility.
fn accessors(members: &[Member<'_>]) -> usize {
    members
        .iter()
        .filter(|m| m.node.kind == METHOD && is_accessor(m.node))
        .count()
}

fn public_fields(members: &[Member<'_>]) -> usize {
    members
        .iter()
        .filter(|m| m.node.kind == FIELD && has(m, "public"))
        .map(|m| field_names(m.node).len())
        .sum()
}
