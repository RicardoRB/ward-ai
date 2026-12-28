//! The calls of a file whose callee the file's imports resolve to a dotted name.
use super::batch14::{Call, callee_path, is_keyword, is_splat, parse_call, rebound, resolve};
use super::helpers::{module_definitions, of_kinds};
use super::support::Hit;
use crate::domain::flow::{Aliases, import_aliases};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::Visit;

/// The aliases of a file's imports and its own top-level names, to resolve a dotted path.
pub(super) struct Names {
    aliases: Aliases,
    defined: BTreeSet<String>,
}

impl Names {
    pub(super) fn of(root: &SyntaxNode, unit: &SourceUnit) -> Self {
        Self {
            aliases: import_aliases(root, Some(unit.path())),
            defined: module_definitions(root).into_keys().collect(),
        }
    }

    pub(super) fn resolve(&self, path: &[String]) -> Option<String> {
        resolve(path, &self.aliases, &self.defined)
    }
}

/// Each call whose resolved callee and arguments `keep` accepts.
pub(super) fn calls(root: &SyntaxNode, unit: &SourceUnit, keep: impl Fn(&Call, &str) -> bool) -> Vec<Hit> {
    calls_in(root, unit, |_, call, name| keep(call, name))
}

/// Like `calls`, and `keep` also sees where the call stands.
pub(super) fn calls_in<'t>(
    root: &'t SyntaxNode,
    unit: &SourceUnit,
    keep: impl Fn(&Visit<'t>, &Call, &str) -> bool,
) -> Vec<Hit> {
    let names = Names::of(root, unit);
    of_kinds(root, &["atom_expr"])
        .into_iter()
        .filter(|v: &Visit<'t>| {
            // the callee first: most calls resolve to nothing, and `rebound` reads whole functions
            callee_path(v.node).and_then(|path| names.resolve(&path)).is_some_and(|name| {
                parse_call(v.node).is_some_and(|call| keep(v, &call, &name) && !rebound(v, &call.path))
            })
        })
        .map(|v| Hit::at(v.node.span))
        .collect()
}

pub(super) fn keyword_named(call: &Call, names: &[&str]) -> bool {
    call.arguments.iter().any(|a| is_keyword(a) && names.contains(&a[0].as_str()))
}

pub(super) fn no_splat(call: &Call) -> bool {
    !call.arguments.iter().any(|a| is_splat(a))
}
