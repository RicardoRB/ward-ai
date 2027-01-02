//! `multiple-enumeration`: a sequence of type `IEnumerable<T>` that one run of a method walks
//! twice or more, by a `foreach` or by a LINQ call that reads it whole (`Count`, `Any`, `ToList`,
//! ...). The sequence is a parameter, or a local that starts as the result of a lazy LINQ call, so
//! each walk runs the query again. Nothing may assign the variable, and a walk that is not on one
//! path with the other (two branches of an `if`) does not count. A use that hands the sequence
//! to another method counts for nothing, since the rule cannot see what it does.

use super::body_locals::{Owner, Role, Variable, block_of, methods, scopes_of, variables};
use super::body_paths::most_events;
use super::library::call_of;
use crate::domain::syntax::name;
use std::collections::HashSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use super::Entry;
use ward_analysis_api::domain::types::FactKind;

/// The typed rules of this module, by name.
pub(super) const RULES: &[(&str, Entry)] = &[
    ("multiple-enumeration", (KINDS, &[FactKind::Type, FactKind::Call], find)),
];

pub(super) const KINDS: &[&str] = &["type_", "parameter", "local_variable_declarator", "primary_expression", "argument_value"];
const SEQUENCE: &str = "System.Collections.Generic.IEnumerable";
const ORDERED: &str = "System.Linq.IOrderedEnumerable";
const ENUMERABLE: &str = "System.Linq.Enumerable";
/// The LINQ calls that read the whole sequence at once.
const WHOLE: [&str; 20] = [
    "Count", "LongCount", "Any", "All", "First", "FirstOrDefault", "Last", "LastOrDefault", "Single", "SingleOrDefault", "ToList", "ToArray", "ToDictionary", "ToHashSet", "Sum", "Min", "Max", "Average", "Contains", "SequenceEqual",
];

pub(super) fn find(root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<Span> {
    let scopes = scopes_of(root);
    let mut found = Vec::new();
    for method in methods(root) {
        let Some(block) = block_of(method) else { continue };
        for variable in variables(method, &scopes).iter().filter(|v| lazy_sequence(v, types) && !v.writes()) {
            let walks: HashSet<usize> = variable.uses.iter().filter(|u| walks(u, types)).map(|u| u.ident.span.start_offset()).collect();
            let along = |node: &SyntaxNode| u32::from(node.kind == "simple_name" && name(node).is_some_and(|n| walks.contains(&n.span.start_offset())));
            if walks.len() >= 2 && most_events(block, &along) >= 2 {
                found.push(variable.ident.span);
            }
        }
    }
    found
}

fn is_sequence(ty: Option<&TypeRef>) -> bool {
    ty.is_some_and(|t| t.array_depth == 0 && t.arguments.len() == 1 && (t.name == SEQUENCE || t.name == ORDERED))
}

/// A parameter written as `IEnumerable<T>`, or a local that starts as the result of a lazy LINQ call.
fn lazy_sequence(variable: &Variable<'_>, types: &UnitTypeFacts) -> bool {
    match variable.owner {
        Owner::Parameter => variable.written.and_then(|w| types.type_of(&w.span)).is_some_and(|t| is_sequence(Some(t)) && t.name == SEQUENCE),
        Owner::Local => variable.init.is_some_and(|init| call_of(types, init, ENUMERABLE).is_some_and(|c| is_sequence(c.return_type.as_ref()))),
        Owner::Using => false,
    }
}

/// Whether the use reads the whole sequence: a `foreach` over it, or a LINQ call that does.
fn walks(use_: &super::body_locals::Use<'_>, types: &UnitTypeFacts) -> bool {
    if use_.captured {
        return false;
    }
    match use_.role {
        Role::Foreach => true,
        Role::Receiver => use_.member().is_some_and(|m| WHOLE.contains(&m.as_str())) && use_.call().is_some_and(|call| call_of(types, call, ENUMERABLE).is_some()),
        _ => false,
    }
}
