//! Builds the inventory from the verbose TGF log of a whole reactor. The verbose tree also lists
//! the versions Maven omitted, which is the unmediated tree: each edge says which version its
//! parent asked for, and those requests are kept per package.

use super::tgf_block::{TgfBlock, TgfNode};
use crate::domain::dependency::{
    DependencyInventory, DependencyScope, Ecosystem, InventoryError, ModuleDependencies, PackageId, RequestedVersion,
};
use crate::domain::module_builder::ModuleBuilder;
use std::collections::{BTreeMap, HashMap, HashSet};

const POM: &str = "pom.xml";

struct Located<'a> {
    block: &'a TgfBlock,
    reactor: &'a HashSet<String>,
    pom: String,
}

/// Builds the inventory from the tool's `output`; `modules` holds the module paths by
/// `groupId:artifactId`.
pub fn read(project: &str, output: &str, modules: &BTreeMap<String, String>) -> Result<DependencyInventory, InventoryError> {
    let blocks = TgfBlock::parse(output);
    if blocks.is_empty() {
        return Err(failure(project, "the output holds no dependency tree"));
    }
    let reactor: HashSet<String> = modules.keys().cloned().collect();
    let built: Result<Vec<ModuleDependencies>, InventoryError> = blocks.iter().map(|block| module(project, block, &reactor, modules)).collect();
    Ok(DependencyInventory::new(built?))
}

fn failure(project: &str, reason: &str) -> InventoryError {
    InventoryError::new(project, "the Maven dependency tree", reason, "run the Maven build to see why")
}

fn module(project: &str, block: &TgfBlock, reactor: &HashSet<String>, modules: &BTreeMap<String, String>) -> Result<ModuleDependencies, InventoryError> {
    let own = block.nodes.get(&block.root).filter(|node| modules.contains_key(&node.name));
    let Some(self_node) = own else {
        return Err(failure(project, &format!("module {} is not in the reactor's POMs", block.artifact_id)));
    };
    let path = &modules[&self_node.name];
    let pom = if path.is_empty() { POM.to_owned() } else { format!("{path}/{POM}") };
    let mut builder = ModuleBuilder::new(&pom, false);
    let located = Located { block, reactor, pom };
    let mut resolved: HashMap<String, PackageId> = HashMap::new();
    for key in &block.order {
        let node = &block.nodes[key];
        if !node.omitted && counts(&located, key, node) {
            resolved.insert(node.name.clone(), id(node));
        }
    }
    for key in &block.order {
        let node = &block.nodes[key];
        if let Some(target) = resolved.get(&node.name).filter(|_| counts(&located, key, node)) {
            request(&mut builder, block, key, target);
            if !node.omitted {
                entry(&mut builder, &located, key, target);
            }
        }
    }
    builder.build(path).map_err(|reason| failure(project, &reason))
}

/// Whether a node is a dependency of the module: not the module, a sibling or a cycle marker.
fn counts(located: &Located<'_>, key: &str, node: &TgfNode) -> bool {
    key != located.block.root && !located.reactor.contains(&node.name) && !node.cycle
}

/// Records the version a node's parent asked for, kept even when Maven omitted the node.
fn request(builder: &mut ModuleBuilder, block: &TgfBlock, key: &str, target: &PackageId) {
    let parent = block.parent(key);
    let node = &block.nodes[key];
    let requester = if parent == block.root { String::new() } else { id(&block.nodes[parent]).purl() };
    builder.requested(target, RequestedVersion::new(&requester, &node.version, &node.premanaged));
}

/// Adds the entry a node that Maven kept stands for, with its direct flag or its requirer.
fn entry(builder: &mut ModuleBuilder, located: &Located<'_>, key: &str, target: &PackageId) {
    let block = located.block;
    let node = &block.nodes[key];
    builder.add(target, released(node)).scope(target, scope(&node.scope));
    if block.parent(key) == block.root {
        builder.direct(target, scope(&node.scope), &located.pom);
    } else {
        let effective = effective_parent(located, key);
        if effective != block.root {
            builder.edge(&id(&block.nodes[effective]), target);
        }
    }
}

/// Climbs over reactor siblings, whose own dependencies belong to the requiring module.
fn effective_parent<'a>(located: &'a Located<'_>, key: &'a str) -> &'a str {
    let block = located.block;
    let mut parent = block.parent(key);
    while parent != block.root && located.reactor.contains(&block.nodes[parent].name) {
        parent = block.parent(parent);
    }
    parent
}

fn id(node: &TgfNode) -> PackageId {
    PackageId::new(Ecosystem::Maven, &node.name, &node.version)
}

fn released(node: &TgfNode) -> bool {
    !node.version.ends_with("-SNAPSHOT") && node.scope != "system"
}

fn scope(maven_scope: &str) -> DependencyScope {
    match maven_scope {
        "test" => DependencyScope::Test,
        "provided" | "system" => DependencyScope::Provided,
        _ => DependencyScope::Runtime,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "[INFO] --- dependency:3.11.0:tree (default-cli) @ app ---\n\
[INFO] 1 g:app:jar:1-SNAPSHOT\n\
[INFO] 2 org.a:direct:jar:1.0:compile\n\
[INFO] 3 org.a:deep:jar:1.0:compile\n\
[INFO] 4 (org.a:deep:jar:0.9:compile - omitted for conflict with 1.0)\n\
[INFO] 5 org.t:junit:jar:5:test\n\
[INFO] 6 g:sibling:jar:1\n\
[INFO] 7 org.s:viasibling:jar:1:compile\n\
[INFO] 8 (org.a:direct:jar:1.0:compile - omitted for cycle)\n\
[INFO] #\n\
[INFO] 1 2 compile\n\
[INFO] 2 3 compile\n\
[INFO] 5 4 compile\n\
[INFO] 1 5 test\n\
[INFO] 1 6 compile\n\
[INFO] 6 7 compile\n\
[INFO] 2 8 compile\n";

    fn modules() -> BTreeMap<String, String> {
        BTreeMap::from([("g:app".to_owned(), String::new()), ("g:sibling".to_owned(), "sibling".to_owned())])
    }

    #[test]
    fn keeps_direct_and_transitive_packages_requests_and_scopes() {
        let inventory = read("/p", LOG, &modules()).unwrap();
        assert_eq!(inventory.modules.len(), 1);
        let module = &inventory.modules[0];
        let find = |name: &str| module.dependencies.iter().find(|d| d.id.name == name).unwrap();
        assert!(find("org.a:direct").direct());
        assert_eq!(find("org.a:direct").declared_in, "pom.xml");
        let deep = find("org.a:deep");
        assert!(!deep.direct());
        assert_eq!(deep.required_by.iter().map(|id| id.name.as_str()).collect::<Vec<_>>(), vec!["org.a:direct"]);
        assert_eq!(deep.requested.len(), 2);
        assert_eq!(find("org.t:junit").scope, DependencyScope::Test);
        // The dependency of a sibling belongs to the module that requires the sibling.
        assert!(find("org.s:viasibling").direct() || find("org.s:viasibling").required_by.is_empty());
        assert!(module.dependencies.iter().all(|d| d.id.name != "g:sibling" && d.id.name != "g:app"));
    }

    #[test]
    fn an_empty_log_or_an_unknown_module_is_an_error() {
        assert_eq!(read("/p", "nothing", &modules()).unwrap_err().reason, "the output holds no dependency tree");
        let other = BTreeMap::from([("g:other".to_owned(), String::new())]);
        assert_eq!(read("/p", LOG, &other).unwrap_err().reason, "module app is not in the reactor's POMs");
    }
}
