//! `value-range-condition`: a condition on an integral variable that the guards around it already
//! decide, such as `x > 5` inside `if (x > 10)`.
use crate::domain::checks::jsyntax::{assignment_target, is_assignment};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};

const INTEGRAL: [&str; 4] = ["int", "long", "short", "byte"];
const COMPARISONS: [&str; 6] = ["'>'", "'>='", "'<'", "'<='", "'=='", "'!='"];
const DECLARATIONS: [&str; 2] = ["formalParameter", "localVariableDeclaration"];
const BINARY_PARTS: usize = 3;
const CONDITION: usize = 2;
const BRANCH: usize = 4;
const ELSE_BRANCH: usize = 6;
const MAX_DIGITS: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Range {
    low: i64,
    high: i64,
}

const ANY: Range = Range {
    low: i64::MIN,
    high: i64::MAX,
};
const NONE: Range = Range { low: 1, high: 0 };

impl Range {
    fn bounded(low: i64, high: i64) -> Self {
        if low > high { NONE } else { Self { low, high } }
    }

    fn is_empty(self) -> bool {
        self.low > self.high
    }

    fn holding(self, op: &str, constant: i64) -> Self {
        match op {
            "'>'" => Self::bounded(self.low.max(constant + 1), self.high),
            "'>='" => Self::bounded(self.low.max(constant), self.high),
            "'<'" => Self::bounded(self.low, self.high.min(constant - 1)),
            "'<='" => Self::bounded(self.low, self.high.min(constant)),
            "'=='" => Self::bounded(self.low.max(constant), self.high.min(constant)),
            "'!='" if self.low == constant && self.high == constant => NONE,
            _ => self,
        }
    }

    fn decides(self, op: &str, constant: i64) -> bool {
        let can_hold = !self.holding(op, constant).is_empty();
        let can_fail = !self.holding(negate(op), constant).is_empty();
        !self.is_empty() && can_hold != can_fail
    }
}

fn negate(op: &str) -> &'static str {
    match op {
        "'>'" => "'<='",
        "'>='" => "'<'",
        "'<'" => "'>='",
        "'<='" => "'>'",
        "'=='" => "'!='",
        _ => "'=='",
    }
}

fn mirror(op: &str) -> &str {
    match op {
        "'>'" => "'<'",
        "'>='" => "'<='",
        "'<'" => "'>'",
        "'<='" => "'>='",
        other => other,
    }
}

type Env = BTreeMap<String, Range>;

struct Comparison {
    variable: String,
    op: String,
    constant: i64,
}

struct Walker {
    tracked: BTreeSet<String>,
    hits: Vec<Hit>,
}

/// The finder of `value-range-condition`.
pub fn value_range_condition() -> FindBoxed {
    Box::new(|root, _| {
        let mut hits = Vec::new();
        let kinds = ["methodDeclaration", "constructorDeclaration"];
        for visit in visits(root, &|kind| kinds.contains(&kind)) {
            let mut walker = Walker {
                tracked: tracked(visit.node),
                hits: Vec::new(),
            };
            walker.visit(visit.node, &Env::new());
            hits.extend(walker.hits);
        }
        hits
    })
}

impl Walker {
    fn visit(&mut self, node: &SyntaxNode, env: &Env) {
        if node.kind == "classBody" {
            return;
        }
        if is_guard(node) {
            self.guard(node, env);
            return;
        }
        for child in &node.children {
            self.visit(child, env);
        }
    }

    fn guard(&mut self, statement: &SyntaxNode, env: &Env) {
        let parts = &statement.children;
        let condition = &parts[CONDITION];
        self.evaluate(condition, env);
        let body = &parts[BRANCH];
        let inside = self.narrowed(condition, true, env, body);
        self.visit(body, &inside);
        if let Some(other) = parts.get(ELSE_BRANCH) {
            let inside = self.narrowed(condition, false, env, other);
            self.visit(other, &inside);
        }
    }

    fn evaluate(&mut self, node: &SyntaxNode, env: &Env) {
        let condition = unwrap(node);
        let parts = &condition.children;
        let op = operator(condition);
        if op == "'&&'" || op == "'||'" {
            self.evaluate(&parts[0], env);
            let next = self.narrow(&parts[0], op == "'&&'", env);
            self.evaluate(&parts[2], &next);
        } else if is_negation(condition) {
            self.evaluate(&parts[1], env);
        } else if let Some(cmp) = self.comparison(condition) {
            let held = env.get(&cmp.variable).copied().unwrap_or(ANY);
            if held.decides(&cmp.op, cmp.constant) {
                self.hits.push(Hit::with(condition.span, text(condition)));
            }
        }
    }

    fn narrowed(&self, condition: &SyntaxNode, truth: bool, env: &Env, region: &SyntaxNode) -> Env {
        let mut next = self.narrow(condition, truth, env);
        let mut written = assigned(region);
        written.extend(assigned(condition));
        next.retain(|name, _| !written.contains(name));
        next
    }

    fn narrow(&self, node: &SyntaxNode, truth: bool, env: &Env) -> Env {
        let condition = unwrap(node);
        let parts = &condition.children;
        let op = operator(condition);
        if is_negation(condition) {
            return self.narrow(&parts[1], !truth, env);
        }
        if (truth && op == "'&&'") || (!truth && op == "'||'") {
            let first = self.narrow(&parts[0], truth, env);
            return self.narrow(&parts[2], truth, &first);
        }
        let Some(cmp) = self.comparison(condition) else {
            return env.clone();
        };
        let held = if truth { cmp.op.as_str() } else { negate(&cmp.op) };
        let before = env.get(&cmp.variable).copied().unwrap_or(ANY);
        let mut next = env.clone();
        next.insert(cmp.variable, before.holding(held, cmp.constant));
        next
    }

    fn comparison(&self, node: &SyntaxNode) -> Option<Comparison> {
        let [left, op, right] = node.children.as_slice() else {
            return None;
        };
        if !COMPARISONS.contains(&op.kind.as_str()) {
            return None;
        }
        let (left, right) = (text(left), text(right));
        if self.tracked.contains(&left) && literal(&right) {
            return Some(Comparison {
                variable: left,
                op: op.kind.to_string(),
                constant: right.parse().ok()?,
            });
        }
        if self.tracked.contains(&right) && literal(&left) {
            return Some(Comparison {
                variable: right,
                op: mirror(&op.kind).to_owned(),
                constant: left.parse().ok()?,
            });
        }
        None
    }
}

fn literal(written: &str) -> bool {
    let digits = written.strip_prefix('-').unwrap_or(written);
    (1..=MAX_DIGITS).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit())
}

fn operator(node: &SyntaxNode) -> &str {
    match node.children.as_slice() {
        [_, op, _] => &op.kind,
        _ => "",
    }
}

fn is_guard(node: &SyntaxNode) -> bool {
    node.kind == "statement"
        && node.children.len() > BRANCH
        && matches!(node.children[0].kind.as_str(), "'if'" | "'while'")
}

fn is_negation(node: &SyntaxNode) -> bool {
    node.children.len() == 2 && node.children[0].kind == "'!'"
}

fn unwrap(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while current.children.len() == 1
        || (current.children.len() == BINARY_PARTS && current.children[0].kind == "'('")
    {
        current = &current.children[current.children.len() / 2];
    }
    current
}

fn assigned(region: &SyntaxNode) -> BTreeSet<String> {
    let nodes = all_descendants(region);
    let mut names: BTreeSet<String> = nodes
        .iter()
        .filter(|n| is_assignment(n))
        .map(|n| assignment_target(n))
        .collect();
    let step = |kind: &str| matches!(kind, "'++'" | "'--'");
    names.extend(
        nodes
            .iter()
            .filter(|n| n.children.len() == 2)
            .filter(|n| step(&n.children[1].kind) || step(&n.children[0].kind))
            .map(|n| text(n).replace(['+', '-'], "")),
    );
    names
}

fn tracked(method: &SyntaxNode) -> BTreeSet<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut integral = BTreeSet::new();
    for node in all_descendants(method) {
        if !DECLARATIONS.contains(&node.kind.as_str()) {
            continue;
        }
        let wanted = node
            .children
            .iter()
            .find(|c| matches!(c.kind.as_str(), "typeType" | "typeTypeOrVoid"))
            .is_some_and(|ty| INTEGRAL.contains(&text(ty).as_str()));
        for id in all_descendants(node)
            .into_iter()
            .filter(|n| n.kind == "variableDeclaratorId")
        {
            let name = text(id);
            *counts.entry(name.clone()).or_default() += 1;
            if wanted {
                integral.insert(name);
            }
        }
    }
    integral.retain(|name| counts.get(name) == Some(&1));
    integral
}
