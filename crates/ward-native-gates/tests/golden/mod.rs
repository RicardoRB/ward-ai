//! Renders an inventory as the golden text of `expected.txt` (the `InventoryFixtures` of 0.12.x),
//! and gives the tests their fixtures. An inventory read keeps the graph it resolved under the
//! project it reads, and the gates of this repository read every fixture as a project of their own,
//! so a test reads a copy and never the committed folder.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use ward_native_gates::domain::dependency::{DependencyInventory, DependencyRelation, Ecosystem};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/fixtures/dependency-inventory")
}

/// The copy of a project in a temporary folder of its own, removed when dropped, so also when the
/// test fails.
pub struct ProjectCopy(PathBuf);

impl ProjectCopy {
    /// The committed fixture `name`.
    pub fn of_fixture(name: &str) -> ProjectCopy {
        ProjectCopy::of(&fixtures().join(name))
    }

    /// Every file below `from` but the `.ward` folders: a cache that a gate left is not an input.
    pub fn of(from: &Path) -> ProjectCopy {
        static COPIES: AtomicUsize = AtomicUsize::new(0);
        let number = COPIES.fetch_add(1, Ordering::Relaxed);
        let copy = ProjectCopy(std::env::temp_dir().join(format!("ward-inventory-{}-{number}", std::process::id())));
        remove(&copy.0);
        copy_tree(from, &copy.0);
        copy
    }

    pub fn root(&self) -> &Path {
        &self.0
    }
}

impl Drop for ProjectCopy {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

fn remove(folder: &Path) {
    ward_analysis_api::domain::best_effort::best_effort("temp-dir-removal-failed", std::fs::remove_dir_all(folder));
}

/// Writes the bytes rather than copying the file, so a read-only original gives a writable copy
/// that can be removed on every platform.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("folder");
    for entry in std::fs::read_dir(from).expect("read") {
        let entry = entry.expect("entry");
        if entry.file_name() != ".ward" {
            copy_entry(&entry.path(), &to.join(entry.file_name()));
        }
    }
}

fn copy_entry(from: &Path, to: &Path) {
    if from.is_dir() {
        copy_tree(from, to);
    } else {
        std::fs::write(to, std::fs::read(from).expect("read")).expect("write");
    }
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

