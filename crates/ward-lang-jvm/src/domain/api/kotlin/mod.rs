//! The Kotlin reader of the API surface: the types, with Kotlin's visibility, modality and
//! nullability, and the top-level functions and properties of each package as one type named
//! `<package>.<top-level>`, because callers in Kotlin see a package, not the file that declares
//! them.

mod classes;
mod members;
mod types;

use super::jtype::TypeRefs;
use super::scope::{TypeScope, qualified};
use super::syntax::{children, find};
use classes::{TypeReader, declarations, is_type, name_of};
use members::Members;
use std::collections::{BTreeMap, HashSet};
use types::{Refs, imports};
use ward_analysis_api::domain::api::{
    ApiLocation, ApiMember, ApiSurfaceError, ApiSurfaceReader, ApiType, ApiTypeKind, ApiVisibility,
    LibraryExists,
};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;

const TOP_LEVEL: &str = "<top-level>";

/// Reads the public API of Kotlin source files.
#[derive(Debug, Clone, Copy, Default)]
pub struct KotlinApiSurfaceReader;

struct Parsed {
    path: String,
    tree: SyntaxNode,
}

impl ApiSurfaceReader for KotlinApiSurfaceReader {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Kotlin
    }

    fn read(
        &self,
        units: &[SourceUnit],
        frontend: &dyn LanguageFrontend,
        library_exists: LibraryExists<'_>,
    ) -> Result<Vec<ApiType>, ApiSurfaceError> {
        let parsed: Vec<Parsed> = units
            .iter()
            .map(|unit| parse(unit, frontend))
            .collect::<Result<_, _>>()?;
        let mut project = HashSet::new();
        parsed.iter().for_each(|unit| declared_names(&unit.tree, &mut project));
        let exists = |name: &str| project.contains(name) || library_exists(name);
        let mut found = Vec::new();
        let mut top_level = TopLevel::default();
        for unit in &parsed {
            read_unit(unit, &exists, &mut found, &mut top_level);
        }
        found.extend(top_level.types());
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }
}

fn parse(unit: &SourceUnit, frontend: &dyn LanguageFrontend) -> Result<Parsed, ApiSurfaceError> {
    let result = frontend.parse(unit);
    if let Some(first) = result.diagnostics.first() {
        let at = first
            .line()
            .map_or_else(String::new, |line| format!(" at line {line}"));
        return Err(ApiSurfaceError {
            path: unit.path().to_owned(),
            message: format!("syntax error{at}"),
        });
    }
    Ok(Parsed {
        path: unit.path().to_owned(),
        tree: result.tree,
    })
}

/// The declarations at the top level of a file.
fn top_level_objects(tree: &SyntaxNode) -> Vec<&SyntaxNode> {
    let file = find(tree, "kotlinFile").unwrap_or(tree);
    children(file, "topLevelObject")
        .into_iter()
        .filter_map(|top| top.children.first())
        .collect()
}

/// Adds the binary names of the classes a file declares, nested ones included.
fn declared_names(tree: &SyntaxNode, names: &mut HashSet<String>) {
    let package = imports(tree).package;
    for node in top_level_objects(tree).into_iter().filter(|node| is_type(node)) {
        collect(node, &qualified(&package, &name_of(node)), names);
    }
}

fn collect(node: &SyntaxNode, binary: &str, names: &mut HashSet<String>) {
    names.insert(binary.to_owned());
    for nested in declarations(node).into_iter().filter(|nested| is_type(nested)) {
        collect(nested, &format!("{binary}${}", name_of(nested)), names);
    }
}

/// Adds the types of a file to `found` and its top-level members to `top_level`.
fn read_unit(
    unit: &Parsed,
    exists: &dyn Fn(&str) -> bool,
    found: &mut Vec<ApiType>,
    top_level: &mut TopLevel,
) {
    let imports = imports(&unit.tree);
    let imported: HashSet<&String> = imports.single.values().collect();
    let known = |name: &str| imported.iter().any(|i| i.as_str() == name) || exists(name);
    let file = Refs {
        scope: TypeScope::new(&imports, &known),
        refs: TypeRefs::default(),
    };
    let types = TypeReader { path: &unit.path };
    let members = Members::new(&unit.path, file.clone(), false);
    let facade = qualified(&imports.package, TOP_LEVEL);
    for declaration in top_level_objects(&unit.tree) {
        if is_type(declaration) {
            let binary = qualified(&imports.package, &name_of(declaration));
            types.read(declaration, &binary, &file, found);
        } else {
            top_level.add(&facade, members.of(declaration));
        }
    }
}

/// The top-level functions and properties of each package, one type for all its files.
#[derive(Default)]
struct TopLevel {
    members: BTreeMap<String, (ApiLocation, Vec<ApiMember>)>,
}

impl TopLevel {
    fn add(&mut self, name: &str, added: Vec<ApiMember>) {
        let Some(first) = added.first() else {
            return;
        };
        let location = first.location.clone();
        self.members
            .entry(name.to_owned())
            .or_insert_with(|| (location, Vec::new()))
            .1
            .extend(added);
    }

    fn types(self) -> Vec<ApiType> {
        self.members
            .into_iter()
            .map(|(name, (location, members))| ApiType {
                name,
                kind: ApiTypeKind::Object,
                visibility: ApiVisibility::Public,
                is_final: true,
                is_sealed: false,
                is_abstract: false,
                type_parameters: Vec::new(),
                supertypes: Vec::new(),
                members,
                location,
            })
            .collect()
    }
}
