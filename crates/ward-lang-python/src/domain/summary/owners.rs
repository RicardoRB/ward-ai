//! Who owns the object an attribute is stored on, as far as one file tells: a class or function
//! the file names, an imported name, or nobody. The project-wide join decides whether the owner is
//! a class or module of the project (the unused-attribute rule of the engine's symbols stage).
//!
//! The details it writes: `owner:<type>` (an instance of the type, or what a call of it returns),
//! `ref:<name>` (a name the file does not import, such as a class of the file), `import:<dotted>`
//! (an imported name itself) and `foreign` (nobody can name the owner). A leading dot in a dotted
//! name marks a relative import. An object held by `self.<holder>` or `cls.<holder>` has the type
//! that the class gives the holder ([`super::holders`]), else nobody can name it. The objects of the
//! code's own classes are named in [`super::objects`].

use super::bindings::Bindings;
use super::entries;
use super::holders::{self, Holders};
use super::names::{Names, Typed, called, is_dotted};
use super::origins::Origins;
use super::reads;
use crate::domain::syntax::{children, identifier};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

pub(super) const OWNER: &str = "owner:";
const REFERENCE: &str = "ref:";
const IMPORT: &str = "import:";
pub(super) const UNKNOWN: &str = "foreign";
/// How far the block of a compound statement stands after its `test :`.
const HEADER_OFFSET: usize = 2;

/// What a file says about its names, while its statements are walked.
pub(super) struct Owners<'o> {
    names: Names<'o>,
    /// `a.b` holders bound to a call or annotated anywhere in the file.
    dotted: BTreeMap<String, Typed>,
    /// The names bound in the scopes and narrowings around the statement, the innermost last.
    scopes: Vec<(String, Typed)>,
    /// The classes around the statement with what their holders hold, the innermost last.
    classes: Vec<(String, Holders)>,
}

/// What was in force before a node was entered.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    scopes: usize,
    classes: usize,
}

impl<'o> Owners<'o> {
    /// The owners of the module `tree`, with the bindings of its top level in force.
    pub(super) fn of(tree: &SyntaxNode, origins: &'o Origins) -> Self {
        let mut owners = Self { names: Names::of(tree, origins), dotted: BTreeMap::new(), scopes: Vec::new(), classes: Vec::new() };
        collect_dotted(&Bindings { names: &owners.names }, tree, &mut owners.dotted);
        owners.scopes = Bindings { names: &owners.names }.of_scope(tree);
        owners
    }

    /// Brings into force what the node binds for the statements inside it, and returns the mark to
    /// pass to [`Owners::leave`].
    pub(super) fn enter(&mut self, node: &SyntaxNode) -> Mark {
        let mark = self.mark();
        match node.kind.as_str() {
            "funcdef" => {
                let bindings = Bindings { names: &self.names };
                self.scopes.extend(bindings.parameters(node));
                let locals = bindings.of_scope(node);
                self.scopes.extend(locals);
            }
            "classdef" => {
                let locals = Bindings { names: &self.names }.of_scope(node);
                self.scopes.extend(locals);
                if let Some(name) = children(node, "name").into_iter().next() {
                    let holders = holders::of(node, self);
                    self.classes.push((identifier(name), holders));
                }
            }
            _ => {}
        }
        mark
    }

    /// Brings into force what the header of a compound statement says about the block `child`, as
    /// `if isinstance(name, Type)` and `except Error as name` do.
    pub(super) fn narrow(&mut self, parent: &SyntaxNode, child: &SyntaxNode) -> Mark {
        let mark = self.mark();
        if child.kind != "block" && child.kind != "simple_stmts" {
            return mark;
        }
        let Some(at) = parent.children.iter().position(|c| std::ptr::eq(c, child)) else { return mark };
        // The block follows `test :`.
        let Some(header) = at.checked_sub(HEADER_OFFSET).map(|before| &parent.children[before]) else { return mark };
        match parent.kind.as_str() {
            "if_stmt" => Bindings { names: &self.names }.by_test(header, &mut self.scopes),
            "try_stmt" => Bindings { names: &self.names }.by_except(header, &mut self.scopes),
            _ => {}
        }
        mark
    }

    pub(super) fn leave(&mut self, mark: Mark) {
        self.scopes.truncate(mark.scopes);
        self.classes.truncate(mark.classes);
    }

    fn mark(&self) -> Mark {
        Mark { scopes: self.scopes.len(), classes: self.classes.len() }
    }

    /// The innermost class around the statement.
    pub(super) fn class(&self) -> Option<&str> {
        self.classes.last().map(|(name, _)| name.as_str())
    }

    /// What the names of the module stand for.
    pub(super) fn names(&self) -> &Names<'o> {
        &self.names
    }

    /// The detail of the object that `holder` spells.
    pub(super) fn holder(&self, holder: &[&str]) -> String {
        if let Some(callee) = called(holder) {
            return format!("{OWNER}{}", self.names.resolve(&callee));
        }
        if let ["self" | "cls", ".", rest @ ..] = holder {
            return held(self.classes.last().map(|(_, holders)| holders), rest);
        }
        if !is_dotted(holder) {
            return UNKNOWN.to_owned();
        }
        let written = holder.concat();
        let root = holder[0];
        let typed = if holder.len() == 1 { self.lookup(&written) } else { self.dotted.get(&written) };
        if let Some(typed) = typed {
            return typed.as_ref().map_or_else(|| UNKNOWN.to_owned(), |found| format!("{OWNER}{found}"));
        }
        if holder.len() > 1 && self.lookup(root).is_some() {
            return UNKNOWN.to_owned();
        }
        if self.names.is_imported(root) { format!("{IMPORT}{}", self.names.resolve(&written)) } else { format!("{REFERENCE}{written}") }
    }

    /// The one type that the scopes around the statement give `name`.
    pub(super) fn lookup(&self, name: &str) -> Option<&Typed> {
        self.scopes.iter().rev().find(|(bound, _)| bound == name).map(|(_, typed)| typed)
    }

    /// Adds the entries that tell other files the classes and instances of the module, and whose
    /// attributes it reads by name at run time.
    pub(super) fn entries(&mut self, tree: &SyntaxNode, found: &mut BTreeSet<String>) {
        entries::add(tree, &self.names, &self.scopes, found);
        reads::add(tree, self, found);
    }
}

/// The detail of the object that `self.<holder>` holds, by the `holders` of the class around the
/// statement.
fn held(holders: Option<&Holders>, holder: &[&str]) -> String {
    let [name] = holder else { return UNKNOWN.to_owned() };
    let typed = holders.and_then(|holders| holders.get(*name)).and_then(Option::as_ref);
    typed.map_or_else(|| UNKNOWN.to_owned(), |found| format!("{OWNER}{found}"))
}

/// The `a.b` holders of the module that are bound to a call or annotated, each with the one type
/// all their bindings give them.
fn collect_dotted(bindings: &Bindings<'_, '_>, node: &SyntaxNode, dotted: &mut BTreeMap<String, Typed>) {
    if let Some((target, typed)) = bindings.assignment(node)
        && target.contains('.')
        && !matches!(target.split('.').next(), Some("self" | "cls"))
        && typed.is_some()
    {
        let known = dotted.entry(target).or_insert_with(|| typed.clone());
        if *known != typed {
            *known = None;
        }
    }
    node.children.iter().for_each(|child| collect_dotted(bindings, child, dotted));
}
