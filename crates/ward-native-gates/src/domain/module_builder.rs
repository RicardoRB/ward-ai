//! Collects the packages of one module while a source walks its graph, then fixes their scopes.

use super::dependency::{
    Dependency, DependencyRelation, DependencyScope, ModuleDependencies, PackageId, RequestedVersion,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug)]
struct PendingPackage {
    seen: bool,
    released: bool,
    direct: bool,
    line: usize,
    declared_in: String,
    scope: Option<DependencyScope>,
    required_by: BTreeSet<PackageId>,
    requested: BTreeSet<RequestedVersion>,
    configurations: BTreeSet<String>,
}

impl PendingPackage {
    fn new() -> PendingPackage {
        PendingPackage {
            seen: false,
            released: true,
            direct: false,
            line: 0,
            declared_in: String::new(),
            scope: None,
            required_by: BTreeSet::new(),
            requested: BTreeSet::new(),
            configurations: BTreeSet::new(),
        }
    }
}

pub struct ModuleBuilder {
    source: String,
    propagate_scope: bool,
    nodes: BTreeMap<PackageId, PendingPackage>,
}

impl ModuleBuilder {
    pub fn new(source: &str, propagate_scope: bool) -> ModuleBuilder {
        ModuleBuilder { source: source.to_owned(), propagate_scope, nodes: BTreeMap::new() }
    }

    fn node(&mut self, id: &PackageId) -> &mut PendingPackage {
        self.nodes.entry(id.clone()).or_insert_with(PendingPackage::new)
    }

    /// A package seen twice is released only when every sighting was.
    pub fn add(&mut self, id: &PackageId, released: bool) -> &mut ModuleBuilder {
        let node = self.node(id);
        node.released = if node.seen { node.released && released } else { released };
        node.seen = true;
        self
    }

    pub fn edge(&mut self, parent: &PackageId, child: &PackageId) -> &mut ModuleBuilder {
        self.node(parent);
        self.node(child).required_by.insert(parent.clone());
        self
    }

    pub fn direct(&mut self, id: &PackageId, scope: DependencyScope, declared_in: &str) -> &mut ModuleBuilder {
        let node = self.node(id);
        node.direct = true;
        node.declared_in = if node.declared_in.is_empty() {
            declared_in.to_owned()
        } else {
            node.declared_in.as_str().min(declared_in).to_owned()
        };
        self.scope(id, scope)
    }

    pub fn scope(&mut self, id: &PackageId, scope: DependencyScope) -> &mut ModuleBuilder {
        let node = self.node(id);
        node.scope = Some(node.scope.map_or(scope, |own| DependencyScope::widest(own, scope)));
        self
    }

    pub fn requested(&mut self, id: &PackageId, request: RequestedVersion) -> &mut ModuleBuilder {
        self.node(id).requested.insert(request);
        self
    }

    pub fn line(&mut self, id: &PackageId, line: usize) -> &mut ModuleBuilder {
        let node = self.node(id);
        node.line = if node.line == 0 { line } else { node.line.min(line) };
        self
    }

    pub fn configuration(&mut self, id: &PackageId, configuration: &str) -> &mut ModuleBuilder {
        self.node(id).configurations.insert(configuration.to_owned());
        self
    }

    /// Builds the module. A package without a scope is a bug of the source, not of the project:
    /// the error names it.
    pub fn build(mut self, module_path: &str) -> Result<ModuleDependencies, String> {
        if self.propagate_scope {
            propagate(&mut self.nodes);
        }
        let entries: Result<Vec<Dependency>, String> = self
            .nodes
            .into_iter()
            .map(|(id, node)| Ok(Dependency {
                scope: node.scope.ok_or_else(|| format!("No scope for {id}"))?,
                relation: if node.direct { DependencyRelation::Direct } else { DependencyRelation::Transitive },
                released: node.released,
                source: self.source.clone(),
                declared_in: if node.direct { node.declared_in } else { String::new() },
                required_by: node.required_by,
                requested: node.requested,
                configurations: node.configurations,
                line: node.line,
                id,
            }))
            .collect();
        Ok(ModuleDependencies::new(module_path, entries?))
    }
}

/// A child gets the widest scope of the parents that require it, until nothing changes.
fn propagate(nodes: &mut BTreeMap<PackageId, PendingPackage>) {
    let mut children: BTreeMap<PackageId, BTreeSet<PackageId>> = BTreeMap::new();
    for (id, node) in nodes.iter() {
        for parent in &node.required_by {
            children.entry(parent.clone()).or_default().insert(id.clone());
        }
    }
    let mut work: VecDeque<PackageId> = nodes.iter().filter(|(_, node)| node.scope.is_some()).map(|(id, _)| id.clone()).collect();
    while let Some(parent) = work.pop_front() {
        let Some(parent_scope) = nodes.get(&parent).and_then(|node| node.scope) else { continue };
        for child in children.get(&parent).into_iter().flatten() {
            let Some(node) = nodes.get_mut(child) else { continue };
            let wider = node.scope.map_or(parent_scope, |own| DependencyScope::widest(own, parent_scope));
            if node.scope != Some(wider) {
                node.scope = Some(wider);
                work.push_back(child.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::dependency::Ecosystem;

    fn id(name: &str) -> PackageId {
        PackageId::new(Ecosystem::Npm, name, "1.0.0")
    }

    #[test]
    fn a_child_takes_the_widest_scope_of_its_parents() {
        let (app, lib, shared) = (id("app"), id("lib"), id("shared"));
        let mut builder = ModuleBuilder::new("package.json", true);
        builder.direct(&app, DependencyScope::Runtime, "package.json").direct(&lib, DependencyScope::Test, "package.json");
        builder.edge(&app, &shared).edge(&lib, &shared).add(&shared, true);
        let module = builder.build("").unwrap();
        let scope = |name: &str| module.dependencies.iter().find(|d| d.id.name == name).map(|d| d.scope);
        assert_eq!(scope("shared"), Some(DependencyScope::Runtime));
        assert_eq!(scope("lib"), Some(DependencyScope::Test));
    }

    #[test]
    fn released_needs_every_sighting_released_and_declared_in_keeps_the_smallest_file() {
        let a = id("a");
        let mut builder = ModuleBuilder::new("pom.xml", false);
        builder.add(&a, true).add(&a, false).direct(&a, DependencyScope::Runtime, "b/pom.xml").direct(&a, DependencyScope::Test, "a/pom.xml");
        builder.line(&a, 7).line(&a, 3).configuration(&a, "compile");
        let entry = builder.build("m").unwrap().dependencies.remove(0);
        assert_eq!((entry.released, entry.declared_in.as_str(), entry.scope, entry.line), (false, "a/pom.xml", DependencyScope::Runtime, 3));
        assert!(entry.direct());
        assert!(entry.configurations.contains("compile"));
    }

    #[test]
    fn a_package_without_a_scope_is_a_bug() {
        let mut builder = ModuleBuilder::new("x", false);
        builder.add(&id("a"), true);
        assert_eq!(builder.build("").unwrap_err(), "No scope for npm:a:1.0.0");
    }
}
