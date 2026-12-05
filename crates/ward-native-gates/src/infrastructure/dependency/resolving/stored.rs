//! The stored form of a resolved graph: a JSON document of the current format. Anything else is
//! rejected, so a stale or damaged file only costs a new resolution.

use crate::domain::dependency::{Dependency, DependencyInventory, DependencyRelation, DependencyScope, Ecosystem, ModuleDependencies, PackageId, RequestedVersion};
use serde_json::{json, Map, Value};

/// The version of the stored format; part of the cache key.
pub const FORMAT: u64 = 3;

const ECOSYSTEMS: [(Ecosystem, &str); 6] = [
    (Ecosystem::Maven, "MAVEN"),
    (Ecosystem::Npm, "NPM"),
    (Ecosystem::PyPi, "PYPI"),
    (Ecosystem::SwiftUrl, "SWIFT_URL"),
    (Ecosystem::CratesIo, "CRATES_IO"),
    (Ecosystem::NuGet, "NUGET"),
];
const SCOPES: [(DependencyScope, &str); 4] = [
    (DependencyScope::Runtime, "RUNTIME"),
    (DependencyScope::Provided, "PROVIDED"),
    (DependencyScope::Test, "TEST"),
    (DependencyScope::Development, "DEVELOPMENT"),
];

pub fn encode(inventory: &DependencyInventory) -> String {
    let modules: Vec<Value> = inventory.modules.iter().map(module).collect();
    json!({ "format": FORMAT, "modules": modules }).to_string()
}

fn module(module: &ModuleDependencies) -> Value {
    json!({ "path": module.module_path, "dependencies": module.dependencies.iter().map(entry).collect::<Vec<_>>() })
}

fn entry(entry: &Dependency) -> Value {
    let relation = if entry.direct() { "DIRECT" } else { "TRANSITIVE" };
    json!({
        "id": id(&entry.id),
        "relation": relation,
        "scope": name_of(&SCOPES, entry.scope),
        "released": entry.released,
        "source": entry.source,
        "declaredIn": entry.declared_in,
        "requiredBy": entry.required_by.iter().map(id).collect::<Vec<_>>(),
        "requested": entry.requested.iter().map(|request| json!({ "by": request.requester, "version": request.version, "premanaged": request.premanaged })).collect::<Vec<_>>(),
        "line": entry.line,
        "configurations": entry.configurations.iter().collect::<Vec<_>>(),
    })
}

fn id(id: &PackageId) -> Value {
    json!({ "ecosystem": name_of(&ECOSYSTEMS, id.ecosystem), "name": id.name, "version": id.version })
}

fn name_of<T: Copy + PartialEq>(table: &[(T, &'static str)], value: T) -> &'static str {
    table.iter().find(|(found, _)| *found == value).map_or("", |(_, name)| name)
}

/// The inventory of a stored document, or `None` when it is not one of the current format.
pub fn decode(text: &str) -> Option<DependencyInventory> {
    let root: Value = serde_json::from_str(text).ok()?;
    let root = root.as_object()?;
    if root.get("format")?.as_u64()? != FORMAT {
        return None;
    }
    let modules = root.get("modules")?.as_array()?.iter().map(decode_module).collect::<Option<Vec<_>>>()?;
    Some(DependencyInventory { modules })
}

fn decode_module(value: &Value) -> Option<ModuleDependencies> {
    let map = value.as_object()?;
    let dependencies = map.get("dependencies")?.as_array()?.iter().map(decode_entry).collect::<Option<Vec<_>>>()?;
    Some(ModuleDependencies { module_path: text(map, "path")?, dependencies })
}

fn decode_entry(value: &Value) -> Option<Dependency> {
    let map = value.as_object()?;
    Some(Dependency {
        id: decode_id(map.get("id")?)?,
        relation: if text(map, "relation")? == "DIRECT" { DependencyRelation::Direct } else { DependencyRelation::Transitive },
        scope: from_name(&SCOPES, &text(map, "scope")?)?,
        released: map.get("released")?.as_bool()?,
        source: text(map, "source")?,
        declared_in: text(map, "declaredIn")?,
        required_by: map.get("requiredBy")?.as_array()?.iter().map(decode_id).collect::<Option<_>>()?,
        requested: map.get("requested")?.as_array()?.iter().map(decode_request).collect::<Option<_>>()?,
        configurations: map.get("configurations")?.as_array()?.iter().map(|item| item.as_str().map(str::to_owned)).collect::<Option<_>>()?,
        line: map.get("line").and_then(Value::as_u64).and_then(|line| usize::try_from(line).ok()).unwrap_or(0),
    })
}

fn decode_request(value: &Value) -> Option<RequestedVersion> {
    let map = value.as_object()?;
    Some(RequestedVersion { requester: text(map, "by")?, version: text(map, "version")?, premanaged: text(map, "premanaged")? })
}

fn decode_id(value: &Value) -> Option<PackageId> {
    let map = value.as_object()?;
    let (name, version) = (text(map, "name")?, text(map, "version")?);
    let ecosystem = from_name(&ECOSYSTEMS, &text(map, "ecosystem")?)?;
    let valid = !name.trim().is_empty() && !version.trim().is_empty();
    valid.then_some(PackageId { ecosystem, name, version })
}

fn from_name<T: Copy>(table: &[(T, &'static str)], name: &str) -> Option<T> {
    table.iter().find(|(_, found)| *found == name).map(|(value, _)| *value)
}

fn text(map: &Map<String, Value>, key: &str) -> Option<String> {
    map.get(key)?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inventory() -> DependencyInventory {
        let a = PackageId::new(Ecosystem::Maven, "g:a", "1");
        let b = PackageId::new(Ecosystem::Npm, "b", "2");
        let entry = Dependency {
            id: a,
            relation: DependencyRelation::Transitive,
            scope: DependencyScope::Test,
            released: true,
            source: "pom.xml".into(),
            declared_in: "m/pom.xml".into(),
            required_by: [b].into(),
            requested: [RequestedVersion::new("x", "1", "[1,2)")].into(),
            configurations: ["compile".to_owned()].into(),
            line: 7,
        };
        DependencyInventory::new(vec![ModuleDependencies::new("m", vec![entry]), ModuleDependencies::new("", Vec::new())])
    }

    #[test]
    fn a_stored_graph_decodes_to_the_same_inventory() {
        assert_eq!(decode(&encode(&inventory())), Some(inventory()));
    }

    #[test]
    fn another_format_or_a_damaged_document_is_rejected() {
        assert_eq!(decode("{"), None);
        assert_eq!(decode("[]"), None);
        assert_eq!(decode(r#"{"format":2,"modules":[]}"#), None);
        assert_eq!(decode(r#"{"format":3}"#), None);
        assert_eq!(decode(r#"{"format":3,"modules":[{"path":"a"}]}"#), None);
        let blank = encode(&inventory()).replace("\"g:a\"", "\" \"");
        assert_eq!(decode(&blank), None);
        let unknown = encode(&inventory()).replace("\"RUNTIME\"", "\"X\"").replace("\"TEST\"", "\"X\"");
        assert_eq!(decode(&unknown), None);
    }
}
