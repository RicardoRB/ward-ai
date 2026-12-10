//! The Rust reader of the API surface. Module paths follow the files (`src/a/mod.rs` and
//! `src/a.rs` are module `a`); a type is named `crate.a.Type`, and the free functions and constants
//! of a module form one type `crate.a.<top-level>`.
//!
//! shortcut: `#[path]` modules, glob re-exports, macro-generated items, `cfg` and `where` clauses
//! are not read; read them if a crate that uses them shows up.

mod decls;
mod file;
mod krate;
mod members;
mod paths;
mod refs;
mod types;

use decls::Decls;
use file::FileReader;
use std::collections::HashSet;
use ward_analysis_api::domain::api::{ApiSurfaceError, ApiSurfaceReader, ApiType, LibraryExists};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit};
use ward_analysis_api::domain::port::LanguageFrontend;

/// Reads the public API of Rust library crates.
#[derive(Debug, Clone, Copy, Default)]
pub struct RustApiSurfaceReader;

impl ApiSurfaceReader for RustApiSurfaceReader {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Rust
    }

    fn read(
        &self,
        units: &[SourceUnit],
        frontend: &dyn LanguageFrontend,
        _library_exists: LibraryExists<'_>,
    ) -> Result<Vec<ApiType>, ApiSurfaceError> {
        let library: Vec<&SourceUnit> = units.iter().filter(|unit| !paths::skipped(unit.path())).collect();
        let mut decls = Decls::default();
        for unit in &library {
            let result = frontend.parse(unit);
            if let Some(first) = result.diagnostics.first() {
                let at = first.line().map_or_else(String::new, |line| format!(" at line {line}"));
                return Err(ApiSurfaceError { path: unit.path().to_owned(), message: format!("syntax error{at}") });
            }
            FileReader::new(unit.path(), unit.text()).items(&result.tree, &paths::module(unit.path()), &mut decls);
        }
        let roots: HashSet<String> =
            library.iter().filter(|unit| paths::is_root(unit.path())).map(|unit| paths::module(unit.path())).collect();
        Ok(krate::Crate::new(&decls, roots).types())
    }
}
