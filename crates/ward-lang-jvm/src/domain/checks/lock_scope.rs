//! A call inside or outside a lock or loop, as SpotBugs' lock-scope rules ask.
use super::handed_over::innermost_handed_over;
use super::support::{FindBoxed, Hit};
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

/// A call matching `call`, inside or outside a lock and a loop.
pub fn lock_scope_call(call: JavaRegex, lock: Presence, looped: Presence) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| call.is_match(&text(visit.node)))
            .filter(|visit| {
                // A sleep in code that another thread runs holds no lock of the code around it.
                let from = if lock == Presence::Yes {
                    innermost_handed_over(&visit.ancestors).map_or(0, |at| at + 1)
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
