//! Which awaited expressions of a file wait for a time to pass: a promise that a timer settles, a
//! timer of `timers/promises`, a `sleep` or `delay` function, or a function of the file that does
//! one of these. A loop that awaits one is sequential on purpose.

mod bound;
mod collect;
mod syntax;
mod timer_promise;

use super::tree::child_of;
use bound::{Bound, Function, Scope, TIMER, TIMER_MODULES};
use collect::bound_of;
use std::collections::BTreeMap;
use syntax::{ARGUMENTS, Body, array_elements, body_of, function_of, is_promisify, member_of, required_module, single_name, statement_values, statements, unwrapped};
use timer_promise::is_timer_promise;
use ward_analysis_api::domain::ir::SyntaxNode;

/// Packages whose every export is a pause.
const DELAY_PACKAGES: [&str; 2] = ["delay", "sleep-promise"];
/// Names that say a call only waits, wherever the function comes from.
const DELAY_NAMES: [&str; 2] = ["sleep", "delay"];
/// The member that pauses a page under test for a number of milliseconds.
const PAGE_WAIT: &str = "waitForTimeout";

/// The delays of one file. Names are resolved as [`Bound`] does.
pub(super) struct Delays<'t> {
    bound: Bound<'t>,
    /// Whether each function looked up so far is a delay; `false` while it is being read, so a
    /// recursive function does not count.
    known: BTreeMap<(Scope, String), bool>,
}

impl<'t> Delays<'t> {
    /// The delays of the file `root`.
    pub(super) fn of(root: &'t SyntaxNode) -> Self {
        Self { bound: bound_of(root), known: BTreeMap::new() }
    }

    /// Whether awaiting `expression` waits for a time to pass.
    pub(super) fn is_delay(&mut self, expression: &'t SyntaxNode) -> bool {
        let expression = unwrapped(expression);
        if expression.children.first().is_some_and(|first| first.kind == "'new'") {
            return is_timer_promise(&self.bound, expression);
        }
        if expression.children.first().is_some_and(|first| first.kind == "'await'") {
            return expression.children.get(1).is_some_and(|operand| self.is_delay(operand));
        }
        if child_of(expression, ARGUMENTS).is_some() {
            return self.is_delay_call(expression);
        }
        single_name(expression).is_some_and(|name| self.is_delay_value(name))
    }

    /// A name bound to a delay already started: `const pause = sleep(100); await pause;`.
    fn is_delay_value(&mut self, name: &str) -> bool {
        let Some(values) = self.bound.values.get(name).cloned() else {
            return false;
        };
        let key = (Scope::Name, format!("={name}"));
        self.memo(key, |delays| values.iter().all(|value| delays.is_delay(value)))
    }

    fn memo(&mut self, key: (Scope, String), read: impl FnOnce(&mut Self) -> bool) -> bool {
        if let Some(&known) = self.known.get(&key) {
            return known;
        }
        self.known.insert(key.clone(), false);
        let found = read(self);
        self.known.insert(key, found);
        found
    }

    fn is_delay_call(&mut self, call: &'t SyntaxNode) -> bool {
        let Some(callee) = call.children.first() else {
            return false;
        };
        if let Some(name) = single_name(callee) {
            return self.is_delay_name(name);
        }
        match member_of(callee) {
            Some((object, member)) => self.is_delay_member(object, member, call),
            None => false,
        }
    }

    fn is_delay_name(&mut self, name: &str) -> bool {
        if let Some(import) = self.bound.imports.iter().find(|import| import.local == name) {
            let specifier = import.specifier.as_str();
            if DELAY_PACKAGES.contains(&specifier) {
                return true;
            }
            if TIMER_MODULES.contains(&specifier) {
                return import.member == TIMER;
            }
        }
        if self.bound.functions.contains_key(name) {
            return self.is_delay_function(Scope::Name, name);
        }
        match self.bound.values_of(name) {
            Some(values) => self.memo((Scope::Name, name.to_owned()), |delays| values.iter().all(|value| delays.calls_wait(value))),
            None => DELAY_NAMES.contains(&name),
        }
    }

    /// Whether calling the value of a variable waits: the promise form of the timer, a delay package
    /// or a module of the project, a member named for a delay, another name of a delay, or a choice
    /// between two of these (`options.sleep ?? pause`).
    fn calls_wait(&mut self, value: &'t SyntaxNode) -> bool {
        let value = unwrapped(value);
        if let [chosen, operator, default] = value.children.as_slice()
            && matches!(operator.kind.as_str(), "'??'" | "'||'")
        {
            return self.calls_wait(chosen) && self.calls_wait(default);
        }
        if let Some(function) = function_of(value) {
            return self.waits(Function { node: function });
        }
        if is_promisify(value) {
            return self.bound.promisifies_timer(value);
        }
        if let Some(module) = required_module(value) {
            return module.starts_with('.') || DELAY_PACKAGES.contains(&module.as_str());
        }
        if let Some((_, member)) = member_of(value) {
            return DELAY_NAMES.contains(&member);
        }
        single_name(value).is_some_and(|name| self.is_delay_name(name))
    }

    fn is_delay_member(&mut self, object: &'t SyntaxNode, member: &str, call: &'t SyntaxNode) -> bool {
        let object = unwrapped(object);
        let owner = single_name(object);
        if owner == Some("Promise") {
            return matches!(member, "all" | "allSettled") && array_elements(call).into_iter().any(|element| self.is_delay(element));
        }
        if object.children.first().is_some_and(|first| first.kind == "'this'") && self.bound.methods.contains_key(member) {
            return self.is_delay_function(Scope::Method, member);
        }
        if DELAY_NAMES.contains(&member) || member == PAGE_WAIT {
            return true;
        }
        match member {
            TIMER => owner.is_some_and(|owner| self.bound.is_timer_module(owner)),
            "wait" => self.bound.is_scheduler(object),
            _ => false,
        }
    }

    /// Whether every function of that name waits for a delay.
    fn is_delay_function(&mut self, scope: Scope, name: &str) -> bool {
        let table = match scope {
            Scope::Name => &self.bound.functions,
            Scope::Method => &self.bound.methods,
        };
        let functions = table.get(name).cloned().unwrap_or_default();
        self.memo((scope, name.to_owned()), |delays| {
            !functions.is_empty() && functions.iter().all(|function| delays.waits(*function))
        })
    }

    /// Whether a call of the function waits: its expression body is a delay, or a statement that
    /// stands directly in its body awaits or returns one.
    fn waits(&mut self, function: Function<'t>) -> bool {
        match body_of(function.node) {
            Some(Body::Expression(expression)) => self.is_delay(expression),
            Some(Body::Block(block)) => statements(block).into_iter().any(|statement| {
                statement_values(statement).into_iter().any(|(returned, value)| {
                    let awaited = value.children.first().is_some_and(|first| first.kind == "'await'");
                    (returned || awaited) && self.is_delay(value)
                })
            }),
            None => false,
        }
    }
}
