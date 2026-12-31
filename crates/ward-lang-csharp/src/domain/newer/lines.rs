//! Which targets of a project may compile each part of a file, by its `#if` directives.

use super::code::{ConditionalCode, Directive, DirectiveKind};
use super::target::Target;
use std::cell::Cell;
use std::collections::BTreeMap;

/// One open `#if`: the targets that compile what is around it, those for which an earlier branch
/// is known to be taken, those that may compile the current branch and those that surely do.
struct Branch {
    around: Vec<bool>,
    around_surely: Vec<bool>,
    taken: Vec<bool>,
    current: Vec<bool>,
    surely: Vec<bool>,
    /// A condition of this `#if`, or of one around it, asked for a symbol that a `#define` under a
    /// condition Ward cannot decide may have set.
    doubtful: bool,
}

/// For each target, what the file defines: a symbol that may or may not be defined holds none.
type Defined<'d> = Vec<BTreeMap<&'d str, Option<bool>>>;

/// For the text from each directive on, the targets that may compile it; none where a `#define`
/// that may not hold decides it.
pub(super) struct Compiled {
    all: Vec<bool>,
    from: Vec<(usize, Option<Vec<bool>>)>,
}

impl Compiled {
    pub(super) fn new(code: &dyn ConditionalCode, directives: &[Directive], targets: &[Target]) -> Self {
        let all = vec![true; targets.len()];
        let mut defined: Defined<'_> = vec![BTreeMap::new(); targets.len()];
        let mut open: Vec<Branch> = Vec::new();
        let mut from = Vec::new();
        let reader = Reader { code, targets };
        for directive in directives {
            match &directive.kind {
                DirectiveKind::Define(name) => define(&mut defined, open.last(), name, true),
                DirectiveKind::Undefine(name) => define(&mut defined, open.last(), name, false),
                DirectiveKind::If(condition) => {
                    let around = open.last().map_or_else(|| all.clone(), |branch| branch.current.clone());
                    let around_surely = open.last().map_or_else(|| all.clone(), |branch| branch.surely.clone());
                    let doubtful = open.last().is_some_and(|branch| branch.doubtful);
                    let mut branch = Branch { taken: vec![false; targets.len()], current: Vec::new(), surely: Vec::new(), around, around_surely, doubtful };
                    reader.enter(&mut branch, Some(condition), &defined);
                    open.push(branch);
                }
                DirectiveKind::Elif(condition) => {
                    if let Some(branch) = open.last_mut() {
                        reader.enter(branch, Some(condition), &defined);
                    }
                }
                DirectiveKind::Else => {
                    if let Some(branch) = open.last_mut() {
                        reader.enter(branch, None, &defined);
                    }
                }
                DirectiveKind::Endif => {
                    open.pop();
                }
            }
            let compiling = match open.last() {
                Some(branch) => (!branch.doubtful).then(|| branch.current.clone()),
                None => Some(all.clone()),
            };
            from.push((directive.start, compiling));
        }
        Self { all, from }
    }

    /// Whether each target may compile the byte `at`; none where that hangs on a `#define` that may
    /// not hold.
    pub(super) fn at(&self, at: usize) -> Option<&[bool]> {
        let before = self.from.partition_point(|(start, _)| *start <= at);
        before.checked_sub(1).map_or(Some(self.all.as_slice()), |last| self.from[last].1.as_deref())
    }
}

/// What `#define` or `#undef` of `name` in the branch `open` leaves for each target.
fn define<'d>(defined: &mut Defined<'d>, open: Option<&Branch>, name: &'d str, value: bool) {
    for (at, symbols) in defined.iter_mut().enumerate() {
        if open.is_none_or(|branch| branch.surely[at]) {
            symbols.insert(name, Some(value));
        } else if open.is_some_and(|branch| branch.current[at]) && symbols.get(name) != Some(&Some(value)) {
            symbols.insert(name, None);
        }
    }
}

/// Reads the conditions of a file for the targets of its project.
struct Reader<'r> {
    code: &'r dyn ConditionalCode,
    targets: &'r [Target],
}

impl Reader<'_> {
    /// Moves `branch` to its next branch, that of `condition`, or of `#else` without one.
    fn enter(&self, branch: &mut Branch, condition: Option<&str>, defined: &Defined<'_>) {
        for (at, target) in self.targets.iter().enumerate() {
            let asked_doubtful = Cell::new(false);
            let value = condition.map_or(Some(true), |condition| {
                self.code.evaluate(condition, &|symbol| match defined[at].get(symbol) {
                    Some(held) => {
                        asked_doubtful.set(asked_doubtful.get() || held.is_none());
                        *held
                    }
                    None => target.defines(symbol),
                })
            });
            branch.doubtful |= value.is_none() && asked_doubtful.get();
            let open = !branch.taken[at] && value != Some(false);
            set(&mut branch.current, at, branch.around[at] && open);
            set(&mut branch.surely, at, branch.around_surely[at] && open && value == Some(true));
            branch.taken[at] |= value == Some(true);
        }
    }
}

/// Writes `value` at `at` of a list that is filled in order the first time.
fn set(list: &mut Vec<bool>, at: usize, value: bool) {
    match list.get_mut(at) {
        Some(held) => *held = value,
        None => list.push(value),
    }
}
