//! A call whose arguments are named after each other's parameters: two arguments written as plain
//! names, each equal to the name of the parameter the other one is passed to, so they are swapped.
use super::call_match::call_arguments;
use super::support::TypedFind;
use ward_analysis_api::domain::types::FactKind;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

/// What the check reads: the call target, with the names of its parameters.
pub fn need() -> FactNeed {
    FactNeed::of(&["expression"], &[FactKind::Call])
}

fn is_name(written: &str) -> bool {
    !written.is_empty() && written.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') && !written.starts_with(|c: char| c.is_ascii_digit())
}

/// The argument written as a plain name, or as a field of `this`: the name it carries.
fn named(written: &str) -> Option<&str> {
    let name = written.strip_prefix("this.").unwrap_or(written);
    is_name(name).then_some(name)
}

/// A call to a method whose parameter names are known, with two arguments that carry each
/// other's parameter name.
pub fn swapped_arguments() -> TypedFind {
    Box::new(|root, types| {
        visits(root, &|k| k == "expression")
            .into_iter()
            .filter(|visit| {
                let Some(target) = types.call_target(&visit.node.span).filter(|t| !t.is_varargs) else { return false };
                let given: Vec<String> = call_arguments(visit.node).into_iter().map(text).collect();
                let names = &target.parameter_names;
                if names.len() != given.len() || given.len() < 2 {
                    return false;
                }
                let carried: Vec<Option<&str>> = given.iter().map(|g| named(g)).collect();
                (0..names.len()).any(|i| {
                    (i + 1..names.len()).any(|j| {
                        names[i] != names[j] && carried[i] == Some(names[j].as_str()) && carried[j] == Some(names[i].as_str())
                    })
                })
            })
            .map(|visit| visit.node.span)
            .collect()
    })
}
