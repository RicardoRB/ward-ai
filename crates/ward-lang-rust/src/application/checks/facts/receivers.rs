//! The checks on receivers the facts confirm (#1327).
use crate::domain::excuses::{self, excusing};
use crate::domain::fact_lints as facts;
use ward_analysis_engine::application::rule::{BuiltCheck, CheckFactory, RuleBody, forbidden_node};

/// A shape rule whose matches the type facts confirm (#1327): the body holds the shape of a
/// `forbidden-node` rule, and `refine` keeps the matches the facts bear out. A refinement that
/// reads no facts (`typed` false) runs on the file alone.
fn refining(refine: facts::Refine, typed: bool) -> CheckFactory {
    CheckFactory::with_modifiers(move |body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::refined(Box::new(inner), refine, typed)))
    })
}

/// A `forbidden-node` shape of `min` and `max`, kept where both bounds are known and in order.
fn known_clamp() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::known_clamp(Box::new(inner))))
    })
}

/// A `forbidden-node` shape of a peekable iterator bound to a name, kept where the code only iterates it.
fn unused_peekable() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        Ok(BuiltCheck::Unit(facts::only_iterated(facts::refined(Box::new(inner), facts::PEEKABLE_BINDING, true))))
    })
}

/// A `forbidden-node` shape of a spawned child bound to a name, with the children dropped in other ways.
fn zombie_processes() -> CheckFactory {
    CheckFactory::with_modifiers(|body: &RuleBody, table| {
        let inner = forbidden_node(body, table.clone())?;
        let found = facts::zombie_processes(Box::new(inner), body.required("message")?);
        Ok(BuiltCheck::Unit(excusing(found, excuses::zombie_processes)))
    })
}

pub(super) fn checks() -> Vec<(String, CheckFactory)> {
    vec![
        ("rust-zombie-processes".to_owned(), zombie_processes()),
        ("rust-unnecessary-get-then-check".to_owned(), refining(facts::GET_THEN_CHECK, true)),
        ("rust-bool-assert-comparison".to_owned(), refining(facts::BOOL_ASSERT, true)),
        ("rust-manual-instant-elapsed".to_owned(), refining(facts::INSTANT_ELAPSED, true)),
        ("rust-unused-io-amount".to_owned(), refining(facts::IO_AMOUNT, true)),
        ("rust-unused-peekable".to_owned(), unused_peekable()),
        ("rust-manual-clamp".to_owned(), known_clamp()),
    ]
}
