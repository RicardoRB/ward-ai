//! Renders an inventory as the golden text of `expected.txt` (the `InventoryFixtures` of 0.12.x).

use std::path::{Path, PathBuf};
use ward_native_gates::domain::dependency::{DependencyInventory, DependencyRelation, Ecosystem};

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ward-cli/src/test/resources/fixtures/dependency-inventory")
}

fn ecosystem(value: Ecosystem) -> &'static str {
    match value {
        Ecosystem::Maven => "MAVEN",
        Ecosystem::Npm => "NPM",
        Ecosystem::PyPi => "PYPI",
        Ecosystem::SwiftUrl => "SWIFT_URL",
        Ecosystem::CratesIo => "CRATES_IO",
        Ecosystem::NuGet => "NUGET",
    }
}

/// One line per entry: module, package, relation, scope, release, edges and files.
pub fn render(inventory: &DependencyInventory) -> String {
    let mut lines = Vec::new();
    for module in &inventory.modules {
        for entry in &module.dependencies {
            let relation = if entry.relation == DependencyRelation::Direct { "DIRECT" } else { "TRANSITIVE" };
            let by: Vec<&str> = entry.required_by.iter().map(|id| id.name.as_str()).collect();
            lines.push(format!(
                "[{}] {} {} {} {} {}{} from={}{}{}",
                module.module_path,
                ecosystem(entry.id.ecosystem),
                entry.id.name,
                entry.id.version,
                relation,
                entry.scope.name().to_uppercase(),
                if entry.released { "" } else { " unreleased" },
                entry.source,
                if entry.declared_in.is_empty() { String::new() } else { format!(" in={}", entry.declared_in) },
                if by.is_empty() { String::new() } else { format!(" by={}", by.join(",")) },
            ));
        }
        if module.dependencies.is_empty() {
            lines.push(format!("[{}] (none)", module.module_path));
        }
    }
    format!("{}\n", lines.join("\n"))
}

pub fn expected(name: &str) -> String {
    std::fs::read_to_string(fixtures().join(name).join("expected.txt")).expect("expected.txt")
}

