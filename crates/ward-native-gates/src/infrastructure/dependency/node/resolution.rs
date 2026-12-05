//! Resolves one member: its declared dependencies to locked packages, then everything they reach.

use super::lock::NodeLock;
use super::member::{Declared, NodeMember};
use crate::domain::dependency::{DependencyScope, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;
use std::collections::{HashMap, HashSet, VecDeque};

pub struct Located<'a> {
    pub root: &'a str,
    pub lock: &'a NodeLock,
    pub lock_path: &'a str,
    pub offset: &'a str,
    pub workspace: &'a HashMap<String, NodeMember>,
    pub executable: &'a str,
}

pub fn join(first: &str, second: &str) -> String {
    match (first.is_empty(), second.is_empty()) {
        (true, _) => second.to_owned(),
        (_, true) => first.to_owned(),
        _ => format!("{first}/{second}"),
    }
}

pub struct NodeResolution<'a> {
    builder: ModuleBuilder,
    located: &'a Located<'a>,
    seeds: Vec<PackageId>,
    visited: HashSet<String>,
}

impl<'a> NodeResolution<'a> {
    pub fn new(located: &'a Located<'a>) -> NodeResolution<'a> {
        NodeResolution { builder: ModuleBuilder::new(located.lock_path, true), located, seeds: Vec::new(), visited: HashSet::new() }
    }

    pub fn resolve(mut self, member: &NodeMember) -> Result<ModuleDependencies, InventoryError> {
        for declared in &member.declared {
            self.declare(member, declared)?;
        }
        self.reach();
        let located = self.located;
        self.builder.build(&member.path).map_err(|reason| InventoryError::new(located.root, located.lock_path, &reason, "run the package manager's install"))
    }

    fn declare(&mut self, member: &NodeMember, declared: &Declared) -> Result<(), InventoryError> {
        if let Some(sibling) = self.located.workspace.get(&declared.name) {
            self.siblings(sibling, declared.scope);
            return Ok(());
        }
        let manifest = join(&member.path, "package.json");
        let resolved = (self.located.lock.directs)(&join(self.located.offset, &member.path), &declared.name, &declared.range);
        match resolved {
            Some(id) => {
                self.builder.direct(&id, declared.scope, &manifest);
                self.seeds.push(id);
                Ok(())
            }
            None if declared.peer => Ok(()),
            None => Err(InventoryError::new(
                self.located.root,
                self.located.lock_path,
                &format!("the lockfile has no entry for {} declared in {manifest}", declared.name),
                &format!("run `{} install`", self.located.executable),
            )),
        }
    }

    /// A workspace sibling's runtime dependencies belong to the member that requires the sibling.
    fn siblings(&mut self, sibling: &NodeMember, scope: DependencyScope) {
        if !self.visited.insert(sibling.path.clone()) {
            return;
        }
        for declared in &sibling.declared {
            if declared.scope == DependencyScope::Development {
                continue;
            }
            if let Some(nested) = self.located.workspace.get(&declared.name) {
                self.siblings(nested, scope);
            } else if let Some(id) = (self.located.lock.directs)(&join(self.located.offset, &sibling.path), &declared.name, &declared.range) {
                self.builder.scope(&id, scope);
                self.seeds.push(id);
            }
        }
    }

    fn reach(&mut self) {
        let mut work: VecDeque<PackageId> = self.seeds.iter().cloned().collect();
        let mut seen: HashSet<PackageId> = HashSet::new();
        while let Some(id) = work.pop_front() {
            if !seen.insert(id.clone()) {
                continue;
            }
            let locked = self.located.lock.packages.get(&id);
            self.builder.add(&id, locked.is_none_or(|locked| locked.released));
            for child in locked.iter().flat_map(|locked| locked.requires.iter()) {
                self.builder.edge(&id, child);
                work.push_back(child.clone());
            }
        }
    }
}
