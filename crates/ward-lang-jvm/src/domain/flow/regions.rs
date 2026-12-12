//! A `return` or `throw` whose value holds a ternary or a `switch` expression that fixes a local to
//! constants: the statement is one node, so the branches cannot be lowered apart. When every read
//! of the local in the statement is in the condition, the selector or a branch where it is fixed,
//! the local is written clean before the statement. The statement leaves the method, so the clean
//! value does not outlive it.

use super::guards::{Guards, constant_clause};
use super::lowering::BodyLowering;
use super::syntax::{child_of, is_ternary, parts, text, unwrap};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const NESTED: [&str; 2] = ["lambdaExpression", "classBody"];
const SELECTOR_INDEX: usize = 2;
const CLAUSES_START: usize = 5;
const THEN_INDEX: usize = 2;
const ELSE_INDEX: usize = 4;

/// For each local: the span of its first check and the parts of the statement where it is clean.
type Regions<'a> = BTreeMap<String, (Span, Vec<&'a SyntaxNode>)>;

impl BodyLowering {
    /// Writes clean the locals that `statement` fixes to constants in all their reads.
    pub(super) fn record_regions(&mut self, statement: &SyntaxNode) {
        let local = |name: &str| self.accesses.is_local(name);
        let mut found = Regions::new();
        collect(&self.guards, &local, statement, &mut found);
        let cleaned: Vec<(String, Span)> = found
            .into_iter()
            .filter(|(name, (_, regions))| {
                let inside: usize = regions.iter().map(|region| occurrences(region, name)).sum();
                local(name) && inside == occurrences(statement, name)
            })
            .map(|(name, (span, _))| (name, span))
            .collect();
        for (name, span) in cleaned {
            let clean = self.accesses.clean(&name, span);
            self.flow.record(clean, Vec::new());
        }
    }
}

fn collect<'a>(
    guards: &Guards,
    local: &dyn Fn(&str) -> bool,
    node: &'a SyntaxNode,
    found: &mut Regions<'a>,
) {
    if is_ternary(node) {
        ternary(guards, local, node, found);
    } else if node.kind == "switchExpression" {
        switch(node, found);
    }
    for child in &node.children {
        if !NESTED.contains(&child.kind.as_str()) {
            collect(guards, local, child, found);
        }
    }
}

fn add<'a>(found: &mut Regions<'a>, name: String, span: Span, regions: &[&'a SyntaxNode]) {
    found
        .entry(name)
        .or_insert_with(|| (span, Vec::new()))
        .1
        .extend(regions);
}

fn ternary<'a>(
    guards: &Guards,
    local: &dyn Fn(&str) -> bool,
    node: &'a SyntaxNode,
    found: &mut Regions<'a>,
) {
    let inner = parts(node);
    for (when, branch) in [(true, inner[THEN_INDEX]), (false, inner[ELSE_INDEX])] {
        if let Some(name) = guards.fixed(inner[0], when, local) {
            add(found, name, inner[0].span, &[inner[0], branch]);
        }
    }
}

fn switch<'a>(node: &'a SyntaxNode, found: &mut Regions<'a>) {
    let inner = parts(node);
    if inner.len() <= CLAUSES_START {
        return;
    }
    let selector = inner[SELECTOR_INDEX];
    let mut regions = vec![selector];
    let mut constant_so_far = true;
    for clause in &inner[CLAUSES_START..inner.len() - 1] {
        if clause.kind != "switchLabeledRule" {
            continue;
        }
        let falls = parts(clause).iter().any(|part| text(part) == ":");
        let constant = constant_clause(clause);
        constant_so_far &= constant || !falls;
        if constant && (!falls || constant_so_far) {
            regions.extend(child_of(clause, "switchRuleOutcome"));
        }
    }
    add(found, text(unwrap(selector)), selector.span, &regions);
}

fn occurrences(node: &SyntaxNode, name: &str) -> usize {
    if node.children.is_empty() {
        usize::from(text(node) == name)
    } else {
        node.children
            .iter()
            .map(|child| occurrences(child, name))
            .sum()
    }
}
