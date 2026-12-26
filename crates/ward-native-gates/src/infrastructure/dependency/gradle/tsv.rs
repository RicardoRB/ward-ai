//! What the Ward init script writes: one file per project with `EDGE`, `PROJECT` and `UNRESOLVED`
//! lines. Edges whose parent is a project pass through to the module, and the project's own
//! dependencies are the edges whose parent is `-`.

use crate::domain::dependency::{DependencyInventory, DependencyScope, Ecosystem, InventoryError, ModuleDependencies, PackageId};
use crate::domain::module_builder::ModuleBuilder;

const PATH_PREFIX: &str = "# path=";
const SELF: &str = "-";
/// The parts of a coordinate: group, name and version.
const COORDINATE_PARTS: usize = 3;
const EDGE_FIELDS: usize = 4;
const CONFIGURATION: usize = 1;
const PARENT: usize = 2;
const CHILD: usize = 3;

pub fn read(project: &str, files: &[String], build_file: &dyn Fn(&str) -> String) -> Result<DependencyInventory, InventoryError> {
    let mut modules = Vec::new();
    for text in files {
        modules.push(module(project, text, build_file)?);
    }
    Ok(DependencyInventory::new(modules))
}

fn module(project: &str, text: &str, build_file: &dyn Fn(&str) -> String) -> Result<ModuleDependencies, InventoryError> {
    let mut lines = text.lines();
    let Some(path) = lines.next().and_then(|first| first.strip_prefix(PATH_PREFIX)) else {
        return Err(unreadable(project, "a result file has no path line"));
    };
    let declaring = build_file(path);
    let mut builder = ModuleBuilder::new(&declaring, false);
    for line in lines.filter(|line| !line.trim().is_empty()) {
        record(project, path, &mut builder, &line.split('\t').collect::<Vec<_>>(), &declaring)?;
    }
    builder.build(path).map_err(|reason| unreadable(project, &reason))
}

fn record(project: &str, path: &str, builder: &mut ModuleBuilder, fields: &[&str], declaring: &str) -> Result<(), InventoryError> {
    match fields[0] {
        "EDGE" => edge(project, builder, fields, declaring),
        // a dependency on another project: its packages arrive as edges of its component
        "PROJECT" => Ok(()),
        "UNRESOLVED" => {
            let subject = if path.is_empty() { "the root project".to_owned() } else { format!("module {path}") };
            let reason = format!("the dependency {} could not be resolved: {}", field(fields, PARENT), field(fields, CHILD));
            Err(InventoryError::new(project, &subject, &reason, "fix the dependency or the repositories, then run again"))
        }
        _ => Err(unreadable(project, "an unknown result line")),
    }
}

fn edge(project: &str, builder: &mut ModuleBuilder, fields: &[&str], declaring: &str) -> Result<(), InventoryError> {
    if fields.len() != EDGE_FIELDS {
        return Err(unreadable(project, &format!("an edge line has {} fields", fields.len())));
    }
    let child = id(project, fields[CHILD])?;
    let scope = scope(fields[CONFIGURATION]);
    builder.add(&child, !child.version.ends_with("-SNAPSHOT")).scope(&child, scope).configuration(&child, fields[CONFIGURATION]);
    if fields[PARENT] == SELF {
        builder.direct(&child, scope, declaring);
    } else if !fields[PARENT].starts_with("project:") {
        builder.edge(&id(project, fields[PARENT])?, &child);
    }
    Ok(())
}

fn id(project: &str, coordinates: &str) -> Result<PackageId, InventoryError> {
    let parts: Vec<&str> = coordinates.splitn(COORDINATE_PARTS, ':').collect();
    if parts.len() != COORDINATE_PARTS {
        return Err(unreadable(project, "a coordinate is not group:name:version"));
    }
    Ok(PackageId::new(Ecosystem::Maven, &format!("{}:{}", parts[0], parts[1]), parts[2]))
}

/// Processors are development, test classpaths test, runtime runtime, compile-only provided.
fn scope(configuration: &str) -> DependencyScope {
    let name = configuration.to_lowercase();
    if name.contains("annotationprocessor") || name.starts_with("kapt") || name.starts_with("ksp") {
        DependencyScope::Development
    } else if name.contains("test") {
        DependencyScope::Test
    } else if name.ends_with("runtimeclasspath") {
        DependencyScope::Runtime
    } else {
        DependencyScope::Provided
    }
}

fn field<'a>(fields: &[&'a str], index: usize) -> &'a str {
    fields.get(index).copied().unwrap_or("")
}

fn unreadable(project: &str, reason: &str) -> InventoryError {
    InventoryError::new(project, "the Gradle dependency listing", reason, "run the Gradle build to see why")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_file(path: &str) -> String {
        format!("{path}/build.gradle")
    }

    fn failure(text: &str) -> InventoryError {
        read("p", &[text.to_owned()], &build_file).unwrap_err()
    }

    #[test]
    fn edges_become_direct_and_transitive_packages_with_their_scope() {
        let text = "# path=app\nEDGE\truntimeClasspath\t-\tg:a:1.0\nEDGE\truntimeClasspath\tg:a:1.0\tg:b:2.0-SNAPSHOT\nEDGE\ttestCompileClasspath\t-\tg:t:3\nPROJECT\truntimeClasspath\t:lib\nEDGE\truntimeClasspath\tproject::lib\tg:c:4\nEDGE\tannotationProcessor\t-\tg:p:5\nEDGE\tcompileClasspath\t-\tg:o:6\n\n";
        let inventory = read("p", &[text.to_owned()], &build_file).unwrap();
        assert_eq!(inventory.entry_count(), 6);
        let scopes: Vec<_> = inventory.modules[0].dependencies.iter().map(|d| (d.id.name.clone(), d.scope.name())).collect();
        assert!(scopes.contains(&("g:t".to_owned(), "test")));
        assert!(scopes.contains(&("g:p".to_owned(), "development")));
        assert!(scopes.contains(&("g:o".to_owned(), "provided")));
        assert!(scopes.contains(&("g:b".to_owned(), "runtime")));
    }

    #[test]
    fn an_unresolved_dependency_names_the_module() {
        let root = failure("# path=\nUNRESOLVED\truntimeClasspath\tg:a:1\tnot found");
        let nested = failure("# path=app\nUNRESOLVED\tx\tg:a:1\tnot found");
        assert_eq!(root.subject, "the root project");
        assert_eq!(nested.subject, "module app");
        assert_eq!(nested.reason, "the dependency g:a:1 could not be resolved: not found");
        assert!(failure("# path=\nUNRESOLVED").reason.ends_with(": "));
    }

    #[test]
    fn malformed_files_and_lines_are_errors() {
        assert_eq!(failure("").reason, "a result file has no path line");
        assert_eq!(failure("# path=\nWHAT").reason, "an unknown result line");
        assert_eq!(failure("# path=\nEDGE\tx").reason, "an edge line has 2 fields");
        assert_eq!(failure("# path=\nEDGE\tx\t-\tnocolon").reason, "a coordinate is not group:name:version");
        assert_eq!(failure("# path=\nEDGE\tx\tbad\tg:a:1").reason, "a coordinate is not group:name:version");
    }
}
