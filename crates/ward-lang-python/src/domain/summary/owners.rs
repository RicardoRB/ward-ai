//! Who owns the object an attribute is stored on, as far as one file tells: a class or function
//! the file names, an imported name, or nobody. The project-wide join decides whether the owner is
//! a class or module of the project (the unused-attribute rule of the engine's symbols stage).
//!
//! The details it writes: `owner:<type>` (an instance of the type, or what a call of it returns),
//! `ref:<name>` (a name the file does not import, such as a class of the file), `import:<dotted>`
//! (an imported name itself) and `foreign` (nobody can name the owner). A leading dot in a dotted
//! name marks a relative import.

use super::bindings::Bindings;
use super::entries;
use super::names::{Names, Typed, called, is_dotted};
use super::origins::Origins;
use crate::domain::syntax::{text, tokens};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;

const OWNER: &str = "owner:";
const REFERENCE: &str = "ref:";
const IMPORT: &str = "import:";
const UNKNOWN: &str = "foreign";
/// The parts of `target . name`.
const DOTTED_TAIL: usize = 2;

/// What a file says about its names, while its statements are walked.
pub(super) struct Owners<'o> {
    names: Names<'o>,
    /// `a.b` holders bound to a call or annotated anywhere in the file.
    dotted: BTreeMap<String, Typed>,
    /// The names bound in the scopes and narrowings around the statement, the innermost last.
    scopes: Vec<(String, Typed)>,
}

impl<'o> Owners<'o> {
    /// The owners of the module `tree`, with the bindings of its top level in force.
    pub(super) fn of(tree: &SyntaxNode, origins: &'o Origins) -> Self {
        let mut owners = Self { names: Names::of(tree, origins), dotted: BTreeMap::new(), scopes: Vec::new() };
        owners.collect_dotted(tree);
        owners.scopes = Bindings { names: &owners.names }.of_scope(tree);
        owners
    }

    /// Brings into force what the node binds for the statements inside it, and returns the mark to
    /// pass to [`Owners::leave`].
    pub(super) fn enter(&mut self, node: &SyntaxNode) -> usize {
        let mark = self.scopes.len();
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
            }
            _ => {}
        }
        mark
    }

    /// Brings into force what the header of a compound statement says about the block `child`, as
    /// `if isinstance(name, Type)` and `except Error as name` do.
    pub(super) fn narrow(&mut self, parent: &SyntaxNode, child: &SyntaxNode) -> usize {
        let mark = self.scopes.len();
        if child.kind != "block" && child.kind != "simple_stmts" {
            return mark;
        }
        let Some(at) = parent.children.iter().position(|c| std::ptr::eq(c, child)) else { return mark };
        // The block follows `test :`.
        let Some(header) = at.checked_sub(DOTTED_TAIL).map(|before| &parent.children[before]) else { return mark };
        match parent.kind.as_str() {
            "if_stmt" => Bindings { names: &self.names }.by_test(header, &mut self.scopes),
            "try_stmt" => Bindings { names: &self.names }.by_except(header, &mut self.scopes),
            _ => {}
        }
        mark
    }

    pub(super) fn leave(&mut self, mark: usize) {
        self.scopes.truncate(mark);
    }

    /// The detail of an attribute stored on `target`, whose root is not `self` or `cls`.
    pub(super) fn detail(&self, target: &SyntaxNode) -> String {
        let words: Vec<&str> = tokens(target).into_iter().map(text).collect();
        let holder = &words[..words.len().saturating_sub(DOTTED_TAIL)];
        if let Some(callee) = called(holder) {
            return format!("{OWNER}{}", self.names.resolve(&callee));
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

    fn lookup(&self, name: &str) -> Option<&Typed> {
        self.scopes.iter().rev().find(|(bound, _)| bound == name).map(|(_, typed)| typed)
    }

    fn collect_dotted(&mut self, node: &SyntaxNode) {
        let bindings = Bindings { names: &self.names };
        if let Some((target, typed)) = bindings.assignment(node)
            && target.contains('.')
            && !matches!(target.split('.').next(), Some("self" | "cls"))
            && typed.is_some()
        {
            let known = self.dotted.entry(target).or_insert_with(|| typed.clone());
            if *known != typed {
                *known = None;
            }
        }
        node.children.iter().for_each(|child| self.collect_dotted(child));
    }

    /// Adds the entries that tell other files the classes and instances of the module.
    pub(super) fn entries(&self, tree: &SyntaxNode, found: &mut BTreeSet<String>) {
        entries::add(tree, &self.names, &self.scopes, found);
    }
}
