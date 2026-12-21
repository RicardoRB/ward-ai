//! The regions of a body inside which a guard has validated a value.

use super::super::syntax::{children, is_identifier, leaves, words};
use super::guards::{assigns, falsy_implied_by, sets_fixed};
use super::tokens::{self, Call, Range};
use super::validated::{self, GuardUse, SharedValidated};
use std::collections::HashSet;
use ward_analysis_api::domain::ir::SyntaxNode;

const CONJUNCTS: usize = 2;

/// Tracks the guards a body has passed and the regions they cover.
pub struct GuardRegions {
    sites: SharedValidated,
    carried: Vec<GuardUse>,
}

impl GuardRegions {
    pub fn new(sites: SharedValidated) -> Self {
        Self {
            sites,
            carried: Vec::new(),
        }
    }

    pub fn enter_inside(&self, condition: &SyntaxNode, block: &SyntaxNode) {
        let all = words(condition);
        let uses = self.uses(&validated::inside(&all), &all);
        self.sites.enter(stable(uses, &[block]));
    }

    pub fn enter_else(&self, condition: &SyntaxNode, block: &SyntaxNode, lone: bool) {
        let all = words(condition);
        let calls = if lone {
            validated::past(&all)
        } else {
            Vec::new()
        };
        let uses = self.uses(&calls, &all);
        self.sites.enter(stable(uses, &[block]));
    }

    pub fn leave(&self) {
        self.sites.leave();
    }

    pub fn carry(&mut self, condition: &SyntaxNode) {
        let all = words(condition);
        self.carried = self.uses(&validated::past(&all), &all);
    }

    pub fn carry_fallback(
        &mut self,
        condition: &SyntaxNode,
        branch: &SyntaxNode,
        bound: &HashSet<String>,
    ) {
        self.carried = past_fallbacks(self, condition, branch, bound);
    }

    pub fn enter_carried(&mut self, following: &[&SyntaxNode]) -> bool {
        if self.carried.is_empty() {
            return false;
        }
        let carried = std::mem::take(&mut self.carried);
        self.sites.enter(stable(carried, following));
        true
    }

    fn uses(&self, calls: &[Call], all: &[String]) -> Vec<GuardUse> {
        calls
            .iter()
            .flat_map(|call| self.uses_of(call, all))
            .collect()
    }

    fn uses_of(&self, call: &Call, all: &[String]) -> Vec<GuardUse> {
        if let Some(used) = self.sites.charset_use(call, all) {
            return vec![used];
        }
        let positional = validated::positional(all, call);
        let mut uses = Vec::new();
        for position in 0..call.arguments.len() {
            let Some(argument) = validated::argument(all, call, position, positional) else {
                continue;
            };
            let value = &all[argument.value.from..argument.value.to];
            let found =
                self.sites
                    .guard_use(&call.callee, argument.index, call.arguments.len(), value);
            if let Some(used) = found.filter(|used| validated::has_identifier(&used.tokens)) {
                uses.push(used);
            }
        }
        uses
    }
}

fn stable(uses: Vec<GuardUse>, region: &[&SyntaxNode]) -> Vec<GuardUse> {
    let all: Vec<String> = region.iter().flat_map(|node| words(node)).collect();
    uses.into_iter()
        .filter(|used| !assigns(&all, &used.tokens[0]))
        .collect()
}

fn past_fallbacks(
    regions: &GuardRegions,
    condition: &SyntaxNode,
    branch: &SyntaxNode,
    bound: &HashSet<String>,
) -> Vec<GuardUse> {
    guards(regions, &words(condition))
        .into_iter()
        .filter(|used| ends(regions, branch, used, bound))
        .collect()
}

fn guards(regions: &GuardRegions, all: &[String]) -> Vec<GuardUse> {
    let mut found = regions.uses(&validated::past(all), all);
    found.extend(conjunction(regions, all));
    found
}

fn conjunction(regions: &GuardRegions, all: &[String]) -> Vec<GuardUse> {
    let whole = Range::new(0, all.len());
    let parts = tokens::split(all, whole, "and");
    if parts.len() != CONJUNCTS || tokens::has(all, whole, "or") {
        return Vec::new();
    }
    let mut found = Vec::new();
    for index in 0..CONJUNCTS {
        found.extend(truthy_and_negated(
            regions,
            all,
            parts[index],
            parts[1 - index],
        ));
    }
    found
}

fn truthy_and_negated(
    regions: &GuardRegions,
    all: &[String],
    truthy: Range,
    negated: Range,
) -> Vec<GuardUse> {
    if negated.to - negated.from < CONJUNCTS || all[negated.from] != "not" {
        return Vec::new();
    }
    let Some(call) = tokens::call(all, Range::new(negated.from + 1, negated.to)) else {
        return Vec::new();
    };
    regions
        .uses(&[call], all)
        .into_iter()
        .filter(|used| used.tokens.len() == 1 && is_identifier(&used.tokens[0]))
        .filter(|used| falsy_implied_by(all, truthy, &used.tokens[0]))
        .collect()
}

fn ends(
    regions: &GuardRegions,
    branch: &SyntaxNode,
    outer: &GuardUse,
    bound: &HashSet<String>,
) -> bool {
    let name = &outer.tokens[0];
    let assigning: Vec<&SyntaxNode> = leaves(branch)
        .into_iter()
        .filter(|leaf| assigns(&words(leaf), name))
        .collect();
    let Some(last) = assigning.last() else {
        return false;
    };
    sets_fixed(last, name, bound) || nested(regions, last, outer, bound)
}

fn nested(
    regions: &GuardRegions,
    leaf: &SyntaxNode,
    outer: &GuardUse,
    bound: &HashSet<String>,
) -> bool {
    let conditions = children(leaf, "namedexpr_test");
    let blocks = children(leaf, "block");
    if leaf.kind != "if_stmt" || conditions.len() != 1 || blocks.len() != 1 {
        return false;
    }
    guards(regions, &words(conditions[0]))
        .iter()
        .any(|inner| same_guard(inner, outer) && ends(regions, blocks[0], inner, bound))
}

fn same_guard(inner: &GuardUse, outer: &GuardUse) -> bool {
    inner.name == outer.name
        && inner.qualifier == outer.qualifier
        && inner.receiver == outer.receiver
        && inner.tokens == outer.tokens
}
