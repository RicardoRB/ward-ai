//! The Java reader of the API surface: parse every file, then read its classes.

use super::classes::{Entry, body_entries, is_type, top_level, variable_names};
use super::jtype::{JType, TypeRefs, source};
use super::members::{ABSTRACT, FINAL, Kind, MemberReader, flags, visibility};
use super::scope::{Exists, Imports, TypeScope, qualified};
use super::types::{type_list, type_of, type_parameters};
use std::collections::HashSet;
use ward_analysis_api::domain::api::{
    ApiLocation, ApiSurfaceError, ApiSurfaceReader, ApiType, ApiTypeKind, ApiTypeRef, LibraryExists,
};
use ward_analysis_api::domain::ir::{AnalysisLanguage, SourceUnit, SyntaxNode};
use ward_analysis_api::domain::port::LanguageFrontend;

const IMPLICIT_SUPERTYPES: [&str; 3] = ["java.lang.Object", "java.lang.Enum", "java.lang.Record"];

/// Reads the public API of Java source files: the types and members outside code can use.
#[derive(Debug, Clone, Copy, Default)]
pub struct JavaApiSurfaceReader;

/// A parsed source file of the project.
pub(super) struct Parsed {
    pub(super) path: String,
    pub(super) tree: SyntaxNode,
}

impl ApiSurfaceReader for JavaApiSurfaceReader {
    fn language(&self) -> AnalysisLanguage {
        AnalysisLanguage::Java
    }

    fn read(
        &self,
        units: &[SourceUnit],
        frontend: &dyn LanguageFrontend,
        library_exists: LibraryExists<'_>,
    ) -> Result<Vec<ApiType>, ApiSurfaceError> {
        let parsed = parse_all(units, frontend)?;
        let project: HashSet<String> = parsed
            .iter()
            .flat_map(|p| declared_names(&p.tree))
            .collect();
        let mut found = Vec::new();
        for unit in &parsed {
            let imports = Imports::of(&unit.tree);
            let imported: HashSet<&String> = imports.single.values().collect();
            let exists = |name: &str| {
                project.contains(name)
                    || imported.iter().any(|i| i.as_str() == name)
                    || library_exists(name)
            };
            read_unit(unit, &imports, &exists, &mut found);
        }
        found.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(found)
    }
}

/// Parses every unit, failing on the first syntax error.
pub(super) fn parse_all(
    units: &[SourceUnit],
    frontend: &dyn LanguageFrontend,
) -> Result<Vec<Parsed>, ApiSurfaceError> {
    units.iter().map(|unit| parse(unit, frontend)).collect()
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

/// The binary names of the classes a file declares, nested ones included.
fn declared_names(tree: &SyntaxNode) -> Vec<String> {
    let imports = Imports::of(tree);
    let prefix = qualified(&imports.package, "");
    let mut names = Vec::new();
    for holder in tree.children.iter().filter(|c| c.kind == "typeDeclaration") {
        if let Some(entry) = top_level(holder) {
            nested_names(&entry, &prefix, &mut names);
        }
    }
    names
}

fn nested_names(entry: &Entry, prefix: &str, names: &mut Vec<String>) {
    let binary = format!("{prefix}{}", entry.name());
    for inner in body_entries(entry.declaration) {
        if is_type(inner.declaration) {
            nested_names(&inner, &format!("{binary}$"), names);
        }
    }
    names.push(binary);
}

fn read_unit(unit: &Parsed, imports: &Imports, exists: Exists<'_>, found: &mut Vec<ApiType>) {
    let scope = TypeScope::new(imports, exists);
    let prefix = qualified(&imports.package, "");
    let reader = TypeReader { path: &unit.path };
    for holder in unit
        .tree
        .children
        .iter()
        .filter(|c| c.kind == "typeDeclaration")
    {
        if let Some(entry) = top_level(holder) {
            reader.read(&entry, &Outer::top(&prefix, &scope), found);
        }
    }
}

/// What a class inherits from the place it is declared in.
struct Outer<'s, 'a> {
    prefix: String,
    scope: &'s TypeScope<'a>,
    refs: TypeRefs,
    parent: bool,
    in_interface: bool,
}

impl<'s, 'a> Outer<'s, 'a> {
    fn top(prefix: &str, scope: &'s TypeScope<'a>) -> Self {
        Self {
            prefix: prefix.to_owned(),
            scope,
            refs: TypeRefs::default(),
            parent: false,
            in_interface: false,
        }
    }
}

struct TypeReader<'s> {
    path: &'s str,
}

impl TypeReader<'_> {
    fn read(&self, entry: &Entry, outer: &Outer, found: &mut Vec<ApiType>) {
        let declaration = entry.declaration;
        let binary = format!("{}{}", outer.prefix, entry.name());
        let kind = kind_of(declaration);
        let scope = outer.scope.in_class(&binary, &variable_names(declaration));
        let parameters = type_parameters(declaration, &scope);
        let refs = outer.refs.with("C", &parameters);
        let mut access = flags(&entry.modifiers);
        if kind == Kind::Record {
            access |= FINAL;
        }
        let visible = visibility(access, !outer.parent, outer.in_interface);
        let at = ApiLocation {
            path: self.path.to_owned(),
            line: entry.outer.span.start_line(),
            column: entry.outer.span.start_column(),
        };
        let members = MemberReader {
            path: self.path,
            scope: &scope,
            refs: &refs,
            owner: &binary,
            kind,
            type_visibility: visible,
            type_location: &at,
        }
        .members(declaration);
        found.push(ApiType {
            name: source(&binary),
            kind: api_kind(kind),
            visibility: visible,
            is_final: access & FINAL != 0 || matches!(kind, Kind::Record | Kind::Enum),
            is_sealed: entry.has("sealed"),
            is_abstract: access & ABSTRACT != 0 || kind.in_interface(),
            type_parameters: refs.parameters_of(&parameters),
            supertypes: supertypes(declaration, &scope, &refs),
            members,
            location: at,
        });
        let inner = Outer {
            prefix: format!("{binary}$"),
            scope: &scope,
            refs,
            parent: true,
            in_interface: kind.in_interface(),
        };
        for nested in body_entries(declaration)
            .iter()
            .filter(|e| is_type(e.declaration))
        {
            self.read(nested, &inner, found);
        }
    }
}

fn kind_of(declaration: &SyntaxNode) -> Kind {
    match declaration.kind.as_str() {
        "interfaceDeclaration" => Kind::Interface,
        "enumDeclaration" => Kind::Enum,
        "recordDeclaration" => Kind::Record,
        "annotationTypeDeclaration" => Kind::Annotation,
        _ => Kind::Class,
    }
}

fn api_kind(kind: Kind) -> ApiTypeKind {
    match kind {
        Kind::Interface => ApiTypeKind::Interface,
        Kind::Enum => ApiTypeKind::Enum,
        Kind::Record => ApiTypeKind::Record,
        Kind::Annotation => ApiTypeKind::Annotation,
        Kind::Class => ApiTypeKind::Class,
    }
}

/// The written superclass and interfaces, without the implicit `Object`, `Enum` and `Record`.
fn supertypes(declaration: &SyntaxNode, scope: &TypeScope, refs: &TypeRefs) -> Vec<ApiTypeRef> {
    let mut found: Vec<JType> = Vec::new();
    let mut keyword = "";
    for node in &declaration.children {
        let token = super::syntax::token(node);
        if !token.is_empty() {
            keyword = token;
        } else if node.kind == "typeType" && keyword == "extends" {
            found.extend(type_of(node, scope).filter(|t| matches!(t, JType::Class { .. })));
        } else if node.kind == "typeList" && keyword != "permits" {
            found.extend(
                type_list(node, scope)
                    .into_iter()
                    .filter(|t| matches!(t, JType::Class { .. })),
            );
        }
    }
    found
        .iter()
        .filter(|t| !matches!(t, JType::Class { name, .. } if IMPLICIT_SUPERTYPES.contains(&name.as_str())))
        .map(|t| refs.of(t))
        .collect()
}
