//! The layout of module files: which files may be named `mod.rs`, what a `mod.rs` may hold and which files may
//! declare modules that live in other files. The path of the file decides, so a unit named without a directory is
//! read as the file it is called.
use super::Found;
use crate::domain::trees::{child, children, find, text};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The declarations whose place is a named file and not the root file of a module.
const DEFINITIONS: [&str; 10] = [
    "struct_", "enumeration", "union_", "function_", "constantItem", "staticItem", "implementation", "trait_",
    "typeAlias", "externBlock",
];

/// The folders whose files are each the root of a crate of their own.
const ROOT_FOLDERS: [&str; 4] = ["bin", "tests", "examples", "benches"];

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A `mod.rs`, outside the integration tests where the file is the usual way to share code between tests.
pub(super) fn mod_module_files(root: &SyntaxNode, path: &str) -> Vec<Found> {
    let in_tests = path.split('/').take_while(|part| *part != "src").any(|part| part == "tests");
    if file_name(path) == "mod.rs" && !in_tests { vec![Found::sure(root.span)] } else { Vec::new() }
}

/// A module file that is not a `mod.rs` and declares a module that lives in a file of its own.
pub(super) fn self_named_module_files(root: &SyntaxNode, path: &str) -> Vec<Found> {
    if file_name(path) == "mod.rs" || is_crate_root(path) || !declares_outside_modules(root) {
        return Vec::new();
    }
    vec![Found::unsure(root.span)]
}

/// Whether the file is the root of a crate, which no module file names: `lib.rs`, `main.rs`, `build.rs` or a file
/// right under a folder of binaries, tests, examples or benchmarks.
fn is_crate_root(path: &str) -> bool {
    if ["lib.rs", "main.rs", "build.rs"].contains(&file_name(path)) {
        return true;
    }
    let mut parts = path.rsplit('/').skip(1);
    parts.next().is_some_and(|folder| ROOT_FOLDERS.contains(&folder))
}

/// Whether the file holds a `mod name;` that loads its file by the name of the module.
fn declares_outside_modules(node: &SyntaxNode) -> bool {
    (node.kind == "item" && loads_by_name(node)) || node.children.iter().any(declares_outside_modules)
}

fn loads_by_name(item: &SyntaxNode) -> bool {
    let outside = child(item, "visItem")
        .and_then(|visible| child(visible, "module"))
        .is_some_and(|module| child(module, "';'").is_some());
    outside && !children(item, "outerAttribute").any(is_path_attribute)
}

fn is_path_attribute(attribute: &SyntaxNode) -> bool {
    find(attribute, "identifier").is_some_and(|name| text(name) == "path")
}

/// A definition at the top of a `mod.rs`, where the declarations of the submodules belong.
pub(super) fn definition_in_module_root(root: &SyntaxNode, path: &str) -> Vec<Found> {
    if file_name(path) != "mod.rs" {
        return Vec::new();
    }
    children(root, "item").filter(|item| is_definition(item)).map(|item| Found::sure(item.span)).collect()
}

fn is_definition(item: &SyntaxNode) -> bool {
    if let Some(visible) = child(item, "visItem") {
        return visible.children.iter().any(|part| DEFINITIONS.contains(&part.kind.as_str()));
    }
    child(item, "macroItem").and_then(|item| child(item, "macroRulesDefinition")).is_some()
        && !children(item, "outerAttribute").any(|attribute| text(attribute).contains("macro_export"))
}
