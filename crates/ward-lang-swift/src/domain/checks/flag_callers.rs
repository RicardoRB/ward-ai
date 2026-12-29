//! `swift-flag-parameter-only-selects-branch` over the whole project. A call in another file than
//! the function counts only when what it calls is known:
//! - a global function declared once: a call by its bare name;
//! - a method declared once in its type: a bare, `self` or `super` call in the type, an extension
//!   or a type that inherits it, `T.m(..)` for a type method, and `x.m(..)` where the project says
//!   the type of `x` (see `flag_types`): a declared, created or returned value, a singleton, a
//!   closure or the element of an array. A local `let f = x.m` called with a literal counts too.
//!
//! Anything else reports nothing.
//!
//! The check reads the [`FlagFacts`] of each file, which the engine keeps in the cache, and joins
//! them.

use super::flag_facts::{Argument, Binders, Call, FlagParameter, Frame, Function, Literal, Says, Slot, TypeFacts};
pub use super::flag_facts::FlagFacts;
use super::flag_parameter::passes_literal;
use super::flag_reader;
use super::flag_types::DEPTH;
use super::over_facts::FactsCheck;
use std::collections::{BTreeMap, HashMap};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::rule::ProjectMatch;

/// The flag parameters of the project: those a call of their own file or of another file flags.
pub struct FlagParameterCheck {
    message: String,
}

impl FlagParameterCheck {
    /// The check; `{value}` of the message is the name of the parameter.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl FactsCheck for FlagParameterCheck {
    type Facts = FlagFacts;

    fn read(&self, root: &SyntaxNode) -> FlagFacts {
        flag_reader::read(root)
    }

    fn report(&self, mut files: BTreeMap<&str, FlagFacts>) -> Vec<ProjectMatch> {
        let mut scopes = 0;
        for file in files.values_mut() {
            file.renumber(scopes);
            scopes += file.scopes.len();
        }
        let index = Index::of(&files);
        let mut found = Vec::new();
        for (path, file) in &files {
            for flag in file.flags.iter().filter(|flag| flag.called_here || index.called_elsewhere(path, file, flag)) {
                let message = self.message.replace("{value}", &flag.local);
                found.push(ProjectMatch { path: (*path).to_owned(), span: Some(flag.place.0), message });
            }
        }
        found
    }
}

/// The types, functions, declared names and calls of the project.
#[derive(Default)]
pub(super) struct Index<'a> {
    /// The declarations and extensions of each type name.
    pub(super) types: HashMap<&'a str, Vec<&'a TypeFacts>>,
    /// How often each type name is declared, extensions left out.
    pub(super) declarations: HashMap<&'a str, usize>,
    functions: HashMap<&'a str, Vec<&'a Function>>,
    /// What the members of each type declare, by type and name.
    pub(super) properties: HashMap<&'a str, HashMap<&'a str, Vec<&'a Says>>>,
    pub(super) globals: HashMap<&'a str, Vec<&'a Says>>,
    /// The scopes of every file, by the numbers that the frames give them.
    pub(super) scopes: Vec<&'a Binders>,
    calls: HashMap<&'a str, Vec<(&'a str, &'a Call)>>,
}

impl<'a> Index<'a> {
    /// The index of the files, given in path order.
    fn of(files: &'a BTreeMap<&str, FlagFacts>) -> Self {
        let mut index = Self::default();
        for (path, file) in files {
            index.add(path, file);
        }
        index
    }

    fn add(&mut self, path: &'a str, file: &'a FlagFacts) {
        for declared in &file.types {
            if declared.declares {
                *self.declarations.entry(&declared.name).or_default() += 1;
            }
            self.types.entry(&declared.name).or_default().push(declared);
        }
        for function in &file.functions {
            self.functions.entry(&function.name).or_default().push(function);
        }
        for (owner, members) in &file.properties {
            let properties = self.properties.entry(owner).or_default();
            for (name, says) in members {
                properties.entry(name).or_default().extend(says);
            }
        }
        for (name, says) in &file.globals {
            self.globals.entry(name).or_default().extend(says);
        }
        self.scopes.extend(&file.scopes);
        for call in &file.calls {
            self.calls.entry(&call.method).or_default().push((path, call));
        }
    }

    pub(super) fn named_functions(&self, name: &str) -> impl Iterator<Item = &'a Function> {
        self.functions.get(name).into_iter().flatten().copied()
    }

    fn called_elsewhere(&self, path: &str, file: &FlagFacts, flag: &FlagParameter) -> bool {
        let Some(own) = flag.own.and_then(|own| file.functions.get(own)) else { return false };
        let once = self.named_functions(&flag.method).filter(|other| own.owner.is_none() || other.owner == own.owner).count() == 1;
        let one_type = own.owner.as_ref().is_none_or(|owner| self.declarations.get(owner.as_str()) == Some(&1));
        once && one_type
            && self.calls.get(flag.method.as_str()).into_iter().flatten().any(|&(called_in, call)| {
                called_in != path && passes(&call.arguments, &flag.slot, call.through_value) && self.receives(call, &flag.method, own)
            })
    }

    /// Whether a value of type `owner` runs `own` when it is sent its name.
    fn runs(&self, owner: &str, name: &str, own: &Function) -> bool {
        matches!(self.methods(owner, name, DEPTH).as_slice(), [only] if std::ptr::eq(*only, own))
    }

    fn receives(&self, call: &Call, name: &str, own: &Function) -> bool {
        let above: Vec<&Frame> = call.above.iter().collect();
        let inside = enclosing_type(&above);
        let inside_runs = || inside.is_some_and(|inside| self.runs(inside, name, own));
        if own.owner.is_none() {
            return call.receiver.is_none() && !call.super_call && inside.is_none_or(|inside| self.methods(inside, name, DEPTH).is_empty());
        }
        let Some((is_self, receiver)) = &call.receiver else {
            if call.super_call {
                return inside.is_some_and(|inside| self.supertypes(inside).any(|parent| self.runs(parent, name, own)));
            }
            return inside_runs();
        };
        if *is_self {
            return inside_runs();
        }
        match self.type_name_of(receiver) {
            Some(named) => own.is_static && self.runs(named, name, own),
            None => !own.is_static && self.type_of(&receiver.1, &above, DEPTH).is_some_and(|value| self.runs(&value, name, own)),
        }
    }
}

fn passes(arguments: &[Argument], slot: &Slot, through_value: bool) -> bool {
    if through_value {
        return arguments.get(slot.at).is_some_and(|Argument(label, value)| label.is_none() && *value != Literal::Other);
    }
    passes_literal(arguments, slot)
}

/// The name of the innermost type around the frames.
pub(super) fn enclosing_type<'a>(above: &[&'a Frame]) -> Option<&'a str> {
    let innermost = above.iter().rev().find_map(|frame| match frame {
        Frame::Type(name) => Some(name.as_deref()),
        _ => None,
    });
    innermost.flatten()
}
