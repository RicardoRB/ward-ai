//! What a file does with the application object: the calls on it, what it is given to and what is
//! added to it.

use super::chain::{Chain, Link, sole_chain, type_name};
use super::objects::Objects;
use super::summary::{Serving, Summary};
use super::tables::{OTHER_OBJECTS, PAGE_CALLS, PLAIN_CALLS, STATIC_CALLS};
use crate::domain::syntax::child;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The calls of a chain on the application object: each is one that serves no page, one of the
/// project's own extension methods, or else something the check cannot read.
pub fn calls(objects: &Objects, chain: &Chain, found: &mut Summary) {
    let start = match objects.application_start(chain) {
        Some(start) => start,
        None if chain.root_name().is_some_and(|root| objects.apps.contains(&root)) => 0,
        None => return,
    };
    for at in start..chain.links.len() {
        let Link::Member(name, _) = &chain.links[at] else { continue };
        if matches!(chain.links.get(at + 1), Some(Link::Call(_))) {
            if ![PLAIN_CALLS, PAGE_CALLS, STATIC_CALLS].iter().any(|known| known.contains(&name.as_str())) {
                found.unknown.insert(name.clone());
            }
        } else {
            let calls_through = chain.links[at..].iter().any(|l| matches!(l, Link::Call(_)));
            found.serves(Serving::Doubt, calls_through && !OTHER_OBJECTS.contains(&name.as_str()));
            return;
        }
    }
}

/// The methods the application object is given, and the types of the middleware and startups added.
pub fn additions(objects: &Objects, chain: &Chain, found: &mut Summary) {
    for (at, method, arguments) in chain.calls() {
        if arguments.iter().any(|a| child(a, "argument_value").is_some_and(|v| is_application(objects, v))) {
            found.handed.insert(method.clone());
        }
        if method != "UseMiddleware" && method != "UseStartup" {
            continue;
        }
        let generics = at.checked_sub(1).and_then(|before| match chain.links.get(before) {
            Some(Link::Member(_, generics)) => *generics,
            _ => None,
        });
        match generics.and_then(type_name) {
            Some(name) => {
                found.middleware.insert(name);
            }
            None => found.serves(Serving::Doubt, true),
        }
    }
}

/// Whether `value` is an application object, not something read from it.
pub fn is_application(objects: &Objects, value: &SyntaxNode) -> bool {
    let Some(chain) = sole_chain(value) else { return false };
    chain.root_name().is_some_and(|root| objects.apps.contains(&root))
        && chain.links.iter().enumerate().all(|(at, link)| match link {
            Link::Member(_, _) => matches!(chain.links.get(at + 1), Some(Link::Call(_))),
            Link::Call(_) => true,
            Link::Index(_) => false,
        })
}
