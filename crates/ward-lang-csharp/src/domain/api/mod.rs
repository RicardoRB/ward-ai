//! The C# reader of the API surface: the types with their accessibility, the members that code
//! outside the assembly can use, and the accessors of properties and events as methods. Names are
//! read as written, because no semantic model resolves them.

mod members;
mod refs;
mod types;

use crate::domain::syntax::{child, children, text};
use types::TypeReader;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType, ApiVisibility, LibraryExists};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;

/// Reads the public API of C# source files.
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpApiSurfaceReader;

impl ApiSurfaceReader for CSharpApiSurfaceReader {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::CSharp
    }

    fn read(
        &self,
        units: &[SourceUnit],
        frontend: &dyn LanguageFrontend,
        _library_exists: LibraryExists<'_>,
    ) -> Result<Vec<ApiType>, ApiSurfaceError> {
        let mut found = Vec::new();
        for unit in units {
            let result = frontend.parse(unit);
            if let Some(first) = result.diagnostics.first() {
                let at = first.line().map_or_else(String::new, |line| format!(" at line {line}"));
                return Err(ApiSurfaceError {
                    path: unit.path().to_owned(),
                    message: format!("syntax error{at}"),
                });
            }
            if let Some(root) = child(&result.tree, "compilation_unit") {
                let mut reader = TypeReader::new(unit.path(), &mut found);
                members(root, "", &mut reader);
            }
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }
}

/// Reads the declarations of a compilation unit or a namespace body.
fn members(container: &SyntaxNode, namespace: &str, types: &mut TypeReader<'_>) {
    let mut current = namespace.to_owned();
    for member in children(container, "namespace_member_declaration") {
        for declaration in &member.children {
            current = declare(declaration, namespace, &current, types);
        }
    }
}

/// Reads one declaration; returns the namespace the following declarations belong to.
fn declare(declaration: &SyntaxNode, outer: &str, current: &str, types: &mut TypeReader<'_>) -> String {
    match declaration.kind.as_str() {
        "namespace_declaration" => {
            if let Some(body) = child(declaration, "namespace_body") {
                members(body, &join(current, &name_of(declaration)), types);
            }
            current.to_owned()
        }
        "file_scoped_namespace_declaration" => join(outer, &name_of(declaration)),
        "type_declaration" => {
            types.declare(declaration, current, &refs::Variables::new(), ApiVisibility::Package);
            current.to_owned()
        }
        _ => current.to_owned(),
    }
}

fn name_of(declaration: &SyntaxNode) -> String {
    child(declaration, "qualified_identifier").map(text).unwrap_or_default()
}

fn join(prefix: &str, name: &str) -> String {
    if prefix.is_empty() { name.to_owned() } else { format!("{prefix}.{name}") }
}
