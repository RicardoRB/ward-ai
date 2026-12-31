//! Where a variable is sure to hold a value: after code that assigns it on every way through, such
//! as both branches of an `if`, every clause of a `switch` with a `default`, or a `try` and its
//! `catch`. One walk of the file answers for every variable asked about.

use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The variables, by the offset of their declaration, that code assigns on every way through it;
/// none when no way goes through it.
type Assigns = Option<BTreeSet<usize>>;

/// The stretches of the file where each variable is sure to be assigned.
pub struct Assigned(BTreeMap<usize, Vec<(usize, usize)>>);

impl Assigned {
    /// The stretches of `root`, given the variable that each write names, by the write's offset.
    pub fn of(root: &SyntaxNode, writes: &BTreeMap<usize, usize>) -> Self {
        let mut walk = Walk { writes, regions: BTreeMap::new() };
        walk.node(root);
        let mut regions = walk.regions;
        for stretches in regions.values_mut() {
            stretches.sort_unstable();
            let mut furthest = 0;
            for stretch in stretches.iter_mut() {
                furthest = furthest.max(stretch.1);
                stretch.1 = furthest;
            }
        }
        Self(regions)
    }

    /// Whether `variable` is sure to be assigned at `offset`.
    pub fn holds(&self, variable: usize, offset: usize) -> bool {
        self.0.get(&variable).is_some_and(|stretches| {
            let started = stretches.partition_point(|stretch| stretch.0 <= offset);
            started > 0 && offset < stretches[started - 1].1
        })
    }
}

struct Walk<'w> {
    writes: &'w BTreeMap<usize, usize>,
    regions: BTreeMap<usize, Vec<(usize, usize)>>,
}

impl Walk<'_> {
    fn node(&mut self, node: &SyntaxNode) -> Assigns {
        match node.kind.as_str() {
            "returnStatement" | "throwStatement" => {
                self.in_order(node);
                None
            }
            "ifStatement" => self.either(node),
            "switchStatement" => self.switch(node),
            "tryStatement" => self.attempt(node),
            "iterationStatement" => self.iteration(node),
            "functionBody" | "arrowFunctionBody" | "classTail" => {
                self.in_order(node);
                Some(BTreeSet::new())
            }
            "singleExpression" if is_lazy(node) => self.lazy(node),
            _ if node.children.is_empty() => {
                Some(self.writes.get(&node.span.start_offset()).into_iter().copied().collect())
            }
            _ => self.in_order(node),
        }
    }

    /// Parts that run one after the other: what one assigns holds for the rest of the node.
    fn in_order(&mut self, node: &SyntaxNode) -> Assigns {
        let mut sure = BTreeSet::new();
        let mut leaves = false;
        for part in &node.children {
            match self.node(part) {
                Some(assigned) => self.holding(part, node, assigned, &mut sure),
                None => leaves = true,
            }
        }
        (!leaves).then_some(sure)
    }

    fn holding(&mut self, part: &SyntaxNode, whole: &SyntaxNode, assigned: BTreeSet<usize>, sure: &mut BTreeSet<usize>) {
        for variable in assigned {
            if sure.insert(variable) {
                self.regions.entry(variable).or_default().push((part.span.end_offset(), whole.span.end_offset()));
            }
        }
    }

    fn either(&mut self, node: &SyntaxNode) -> Assigns {
        let mut sure = BTreeSet::new();
        let mut branches = Vec::new();
        for part in &node.children {
            if part.kind == "statement" {
                branches.push(self.node(part));
            } else if let Some(assigned) = self.node(part) {
                self.holding(part, node, assigned, &mut sure);
            }
        }
        if branches.len() < 2 {
            return Some(sure);
        }
        branches.into_iter().fold(None, both).map(|in_both| with(in_both, sure))
    }

    fn lazy(&mut self, node: &SyntaxNode) -> Assigns {
        let parts: Vec<Assigns> = node.children.iter().map(|part| self.node(part)).collect();
        let first = parts.first().cloned().flatten().unwrap_or_default();
        match parts.as_slice() {
            [_, _, yes, _, no] => Some(with(both(yes.clone(), no.clone()).unwrap_or_default(), first)),
            _ => Some(first),
        }
    }

    fn switch(&mut self, node: &SyntaxNode) -> Assigns {
        let mut sure = BTreeSet::new();
        let mut clauses = Vec::new();
        let mut default = false;
        for part in &node.children {
            if part.kind != "caseBlock" {
                if let Some(assigned) = self.node(part) {
                    self.holding(part, node, assigned, &mut sure);
                }
                continue;
            }
            for clause in part.children.iter().flat_map(|group| match group.kind.as_str() {
                "caseClauses" => group.children.iter().collect(),
                _ => vec![group],
            }) {
                if clause.children.is_empty() {
                    continue;
                }
                default |= clause.kind == "defaultClause";
                clauses.push((self.node(clause), breaks(clause)));
            }
        }
        if !default {
            return Some(sure);
        }
        // a clause without `break` goes on into the next one
        let mut following: Assigns = Some(BTreeSet::new());
        let mut in_all: Assigns = None;
        for (assigned, broken) in clauses.into_iter().rev() {
            let through = match assigned {
                Some(own) if !broken => following.map(|rest| with(rest, own)),
                other => other,
            };
            in_all = both(in_all, through.clone());
            following = through;
        }
        in_all.map(|all| with(all, sure))
    }

    fn attempt(&mut self, node: &SyntaxNode) -> Assigns {
        let mut block = Some(BTreeSet::new());
        let mut caught = None;
        let mut last = Some(BTreeSet::new());
        let mut catches = false;
        for part in &node.children {
            match part.kind.as_str() {
                "block" => block = self.node(part),
                "catchProduction" => {
                    catches = true;
                    caught = self.node(part);
                }
                "finallyProduction" => last = self.node(part),
                _ => {}
            }
        }
        let tried = if catches { both(block, caught) } else { block };
        Some(with(tried?, last?))
    }

    /// The body of a `do` runs once; of the other loops only the head is sure to.
    fn iteration(&mut self, node: &SyntaxNode) -> Assigns {
        let mut parts = node.children.iter().filter(|part| !part.kind.starts_with('\''));
        let once = parts.next().map(|first| self.node(first).unwrap_or_default());
        parts.for_each(|part| {
            self.node(part);
        });
        Some(once.unwrap_or_default())
    }
}

/// The variables of both ways; a way that nothing goes through says nothing.
fn both(left: Assigns, right: Assigns) -> Assigns {
    match (left, right) {
        (Some(left), Some(right)) => Some(left.intersection(&right).copied().collect()),
        (only, None) | (None, only) => only,
    }
}

fn with(mut all: BTreeSet<usize>, mut more: BTreeSet<usize>) -> BTreeSet<usize> {
    if all.len() < more.len() {
        std::mem::swap(&mut all, &mut more);
    }
    all.extend(more);
    all
}

/// Whether the expression has parts that may not run: after `?`, `&&`, `||` or `??`.
fn is_lazy(node: &SyntaxNode) -> bool {
    node.children.get(1).is_some_and(|operator| {
        matches!(operator.kind.as_str(), "'?'" | "'&&'" | "'||'" | "'??'")
    })
}

/// Whether the statements of the clause end with a `break`.
fn breaks(clause: &SyntaxNode) -> bool {
    let list = clause.children.iter().find(|part| part.kind == "statementList");
    list.and_then(|list| list.children.last())
        .and_then(|statement| statement.children.first())
        .is_some_and(|statement| matches!(statement.kind.as_str(), "breakStatement" | "block"))
}
