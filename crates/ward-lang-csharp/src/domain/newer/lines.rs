//! Which targets of a project may compile each part of a file, by its `#if` directives.

use super::code::{ConditionalCode, Directive, DirectiveKind};
use super::target::Target;
use std::collections::BTreeMap;

/// One open `#if`: the targets that compile what is around it, those for which an earlier branch
/// is known to be taken, and those that may compile the current branch.
struct Branch {
    around: Vec<bool>,
    taken: Vec<bool>,
    current: Vec<bool>,
}

/// For the text from each directive on, whether each target may compile it.
pub(super) struct Compiled {
    all: Vec<bool>,
    from: Vec<(usize, Vec<bool>)>,
}

impl Compiled {
    pub(super) fn new(code: &dyn ConditionalCode, directives: &[Directive], targets: &[Target]) -> Self {
        let all = vec![true; targets.len()];
        let mut defined: BTreeMap<&str, bool> = BTreeMap::new();
        let mut open: Vec<Branch> = Vec::new();
        let mut from = Vec::new();
        for directive in directives {
            match &directive.kind {
                DirectiveKind::Define(name) => {
                    defined.insert(name, true);
                }
                DirectiveKind::Undefine(name) => {
                    defined.insert(name, false);
                }
                DirectiveKind::If(condition) => {
                    let around = open.last().map_or_else(|| all.clone(), |branch| branch.current.clone());
                    let mut branch = Branch { taken: vec![false; targets.len()], current: Vec::new(), around };
                    enter(&mut branch, targets, |target| value(code, condition, target, &defined));
                    open.push(branch);
                }
                DirectiveKind::Elif(condition) => {
                    if let Some(branch) = open.last_mut() {
                        enter(branch, targets, |target| value(code, condition, target, &defined));
                    }
                }
                DirectiveKind::Else => {
                    if let Some(branch) = open.last_mut() {
                        enter(branch, targets, |_| Some(true));
                    }
                }
                DirectiveKind::Endif => {
                    open.pop();
                }
            }
            from.push((directive.start, open.last().map_or_else(|| all.clone(), |branch| branch.current.clone())));
        }
        Self { all, from }
    }

    /// Whether each target may compile the byte `at`.
    pub(super) fn at(&self, at: usize) -> &[bool] {
        let before = self.from.partition_point(|(start, _)| *start <= at);
        before.checked_sub(1).map_or(&self.all, |last| &self.from[last].1)
    }
}

/// Moves `branch` to its next branch, whose condition has the value `value` gives for a target.
fn enter(branch: &mut Branch, targets: &[Target], value: impl Fn(Target) -> Option<bool>) {
    let values: Vec<Option<bool>> = targets.iter().map(|target| value(*target)).collect();
    branch.current = values.iter().enumerate().map(|(at, value)| branch.around[at] && !branch.taken[at] && *value != Some(false)).collect();
    for (taken, value) in branch.taken.iter_mut().zip(values) {
        *taken |= value == Some(true);
    }
}

fn value(code: &dyn ConditionalCode, condition: &str, target: Target, defined: &BTreeMap<&str, bool>) -> Option<bool> {
    code.evaluate(condition, &|symbol| defined.get(symbol).copied().or_else(|| target.defines(symbol)))
}
