//! What a file binds that decides whether a call waits.

use super::super::tree::{arguments_of, child_of};
use super::syntax::{ARGUMENTS, SINGLE, member_of, required_module, single_name, unwrapped};
use crate::domain::project::imports::ImportedName;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) const TIMER_MODULES: [&str; 2] = ["timers/promises", "node:timers/promises"];
const CALLBACK_TIMER_MODULES: [&str; 2] = ["timers", "node:timers"];
pub(super) const TIMER: &str = "setTimeout";
const SCHEDULER: &str = "scheduler";

/// The node of a function of the file, from which its parameters and body are read.
#[derive(Clone, Copy)]
pub(super) struct Function<'t> {
    pub(super) node: &'t SyntaxNode,
}

/// Which namespace a function name is looked up in.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Scope {
    Name,
    Method,
}

/// The names of one file, resolved for the whole file and not scope by scope.
#[derive(Default)]
pub(super) struct Bound<'t> {
    pub(super) imports: Vec<ImportedName>,
    /// The functions that a bare name calls.
    pub(super) functions: BTreeMap<String, Vec<Function<'t>>>,
    /// The members of the classes of the file, which `this.name()` calls.
    pub(super) methods: BTreeMap<String, Vec<Function<'t>>>,
    /// The initial values of the variables.
    pub(super) values: BTreeMap<String, Vec<&'t SyntaxNode>>,
    /// Names that a parameter, variable or function binds.
    pub(super) declared: BTreeSet<String>,
    pub(super) parameters: BTreeSet<String>,
}

impl<'t> Bound<'t> {
    /// The values that variables give `name`, when they decide what a call of it does: a parameter
    /// or an import of that name says nothing of its value, so it counts by its name.
    pub(super) fn values_of(&self, name: &str) -> Option<Vec<&'t SyntaxNode>> {
        let elsewhere = self.parameters.contains(name) || self.imports.iter().any(|import| import.local == name);
        self.values.get(name).filter(|_| !elsewhere).cloned()
    }

    pub(super) fn promisifies_timer(&self, call: &SyntaxNode) -> bool {
        let arguments = child_of(call, ARGUMENTS).map(arguments_of).unwrap_or_default();
        let [argument] = arguments.as_slice() else {
            return false;
        };
        child_of(argument, SINGLE).and_then(single_name) == Some(TIMER) && self.is_callback_timer()
    }

    /// Whether `name` is the whole `timers/promises` module.
    pub(super) fn is_timer_module(&self, name: &str) -> bool {
        self.imports.iter().any(|import| {
            import.local == name && matches!(import.member.as_str(), "*" | "default") && TIMER_MODULES.contains(&import.specifier.as_str())
        }) || self.values.get(name).is_some_and(|values| {
            values.iter().any(|value| required_module(unwrapped(value)).is_some_and(|module| TIMER_MODULES.contains(&module.as_str())))
        })
    }

    /// `scheduler` imported from `timers/promises`, or `timers.scheduler`.
    pub(super) fn is_scheduler(&self, object: &SyntaxNode) -> bool {
        if let Some(name) = single_name(object) {
            return self.imports.iter().any(|import| {
                import.local == name && import.member == SCHEDULER && TIMER_MODULES.contains(&import.specifier.as_str())
            });
        }
        member_of(object).is_some_and(|(owner, member)| {
            member == SCHEDULER && single_name(owner).is_some_and(|owner| self.is_timer_module(owner))
        })
    }

    /// Whether the bare name `setTimeout` is the timer that takes a callback.
    pub(super) fn is_callback_timer(&self) -> bool {
        let imported = self.imports.iter().find(|import| import.local == TIMER);
        match imported {
            Some(import) => CALLBACK_TIMER_MODULES.contains(&import.specifier.as_str()),
            None => !self.declared.contains(TIMER),
        }
    }
}
