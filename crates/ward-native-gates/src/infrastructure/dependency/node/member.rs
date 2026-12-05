//! A member of the workspace: its `package.json`, the dependencies it declares and their scopes.

use crate::domain::dependency::DependencyScope;
use serde_json::Value;
use std::path::Path;

const PEERS: &str = "peerDependencies";

#[derive(Debug, Clone)]
pub struct Declared {
    pub name: String,
    pub range: String,
    pub scope: DependencyScope,
    pub peer: bool,
}

#[derive(Debug, Clone)]
pub struct NodeMember {
    pub path: String,
    /// The package name; workspace siblings are found by it.
    pub name: String,
    /// In declaration order, one entry per name.
    pub declared: Vec<Declared>,
}

impl NodeMember {
    pub fn declares_packages(&self) -> bool {
        self.declared.iter().any(|dependency| !dependency.peer)
    }

    /// The root member and every workspace member below it.
    pub fn read_all(root: &Path) -> Vec<NodeMember> {
        let mut members = vec![NodeMember::read(root, "")];
        for dir in super::workspaces::members(root) {
            let path = dir.strip_prefix(root).map(|rest| rest.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            members.push(NodeMember::read(&dir, &path));
        }
        members
    }

    /// The member at `dir`; an unreadable or invalid `package.json` is an empty manifest.
    pub fn read(dir: &Path, path: &str) -> NodeMember {
        let manifest = std::fs::read_to_string(dir.join("package.json")).ok().and_then(|text| serde_json::from_str::<Value>(&text).ok()).unwrap_or(Value::Null);
        let mut declared = Vec::new();
        for (section, scope) in [
            ("dependencies", DependencyScope::Runtime),
            ("optionalDependencies", DependencyScope::Runtime),
            (PEERS, DependencyScope::Runtime),
            ("devDependencies", DependencyScope::Development),
        ] {
            section_entries(&manifest, &mut declared, section, scope);
        }
        NodeMember { path: path.to_owned(), name: manifest.get("name").and_then(Value::as_str).unwrap_or("").to_owned(), declared }
    }
}

fn section_entries(manifest: &Value, declared: &mut Vec<Declared>, section: &str, scope: DependencyScope) {
    let Some(entries) = manifest.get(section).and_then(Value::as_object) else { return };
    for (name, range) in entries {
        let range = range.as_str().map_or_else(|| range.to_string(), str::to_owned);
        let peer = section == PEERS;
        match declared.iter_mut().find(|own| own.name == *name) {
            Some(own) => {
                own.scope = DependencyScope::widest(own.scope, scope);
                own.peer = own.peer && peer;
            }
            None => declared.push(Declared { name: name.clone(), range, scope, peer }),
        }
    }
}
