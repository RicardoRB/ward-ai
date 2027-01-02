//! A call inside or outside a lock or loop, as SpotBugs' lock-scope rules ask.
use crate::domain::checks::handed_over::innermost_handed_over;
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

/// Whether a lock or loop must, must not, or may surround the call.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Presence {
    /// Either.
    Any,
    /// It must.
    Yes,
    /// It must not.
    No,
}

impl Presence {
    /// The presence of a rule's option value.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "any" => Some(Self::Any),
            "yes" => Some(Self::Yes),
            "no" => Some(Self::No),
            _ => None,
        }
    }

    fn admits(self, present: bool) -> bool {
        self == Self::Any || present == (self == Self::Yes)
    }
}

fn first_is(node: &SyntaxNode, keywords: &[&str]) -> bool {
    node.kind == "statement"
        && node
            .children
            .first()
            .is_some_and(|c| keywords.contains(&c.kind.as_str()))
}

fn synchronized_member(node: &SyntaxNode) -> bool {
    node.kind == "classBodyDeclaration"
        && node
            .children
            .iter()
            .any(|c| c.kind == "modifier" && text(c) == "synchronized")
}

/// The calls with which a thread waits for the task or thread it handed code to.
const WAITS: [&str; 2] = ["get", "join"];

/// Whether the code that holds the lock around `ancestors[at]` waits for it: it calls `get` or
/// `join` on what the code was handed to, directly or through a local that holds that.
fn waited_for(ancestors: &[&SyntaxNode], at: usize) -> bool {
    let task = ancestors[at];
    let Some(locked) = ancestors[..at]
        .iter()
        .rev()
        .find(|a| first_is(a, &["'synchronized'"]) || synchronized_member(a))
    else {
        return false;
    };
    let below = all_descendants(locked);
    let gives = |value: &SyntaxNode, handles: &BTreeSet<String>| {
        std::ptr::eq(value, task)
            || all_descendants(value)
                .into_iter()
                .any(|n| std::ptr::eq(n, task) || n.kind == "identifier" && handles.contains(&text(n)))
    };
    let mut handles = BTreeSet::new();
    for node in &below {
        if let Some((name, value)) = bound(node)
            && gives(value, &handles)
        {
            handles.insert(name);
        }
    }
    below.iter().any(|node| {
        let [receiver, dot, call] = node.children.as_slice() else {
            return false;
        };
        node.kind == "expression"
            && dot.kind == "'.'"
            && call.kind == "methodCall"
            && call.children.first().is_some_and(|name| WAITS.contains(&text(name).as_str()))
            && gives(receiver, &handles)
    })
}

/// The name that a declaration or an assignment gives a value, with the value.
fn bound(node: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let (first, last) = (node.children.first()?, node.children.last()?);
    match node.kind.as_str() {
        "variableDeclarator" => Some((text(first), last)),
        "localVariableDeclaration" if first.kind == "'var'" => Some((text(node.children.get(1)?), last)),
        "expression" if node.children.get(1).is_some_and(|c| c.kind == "'='") => Some((text(first), last)),
        _ => None,
    }
}

/// A call matching `call`, inside or outside a lock and a loop.
pub fn lock_scope_call(call: JavaRegex, lock: Presence, looped: Presence) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| call.is_match(&text(visit.node)))
            .filter(|visit| {
                // A sleep in code that another thread runs holds no lock of the code around it.
                let from = if lock == Presence::Yes {
                    innermost_handed_over(&visit.ancestors)
                        .filter(|at| !waited_for(&visit.ancestors, *at))
                        .map_or(0, |at| at + 1)
                } else {
                    0
                };
                lock.admits(
                    visit.ancestors[from..]
                        .iter()
                        .any(|a| first_is(a, &["'synchronized'"]) || synchronized_member(a)),
                )
            })
            .filter(|visit| {
                looped.admits(
                    visit
                        .ancestors
                        .iter()
                        .any(|a| first_is(a, &["'for'", "'while'", "'do'"])),
                )
            })
            .map(|visit| Hit::at(visit.node.span))
            .collect()
    })
}
