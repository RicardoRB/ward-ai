//! The types every Swift file of a project declares, by module, as `SwiftTypeIndex`,
//! `SwiftTypeDeclarations` and `SwiftSupertypes` collect them.
use super::syntax::{self, Visit, enclosing_names, has_child, inherited_types, is_type_declaration, name_of, path_of};
use crate::domain::checks::trees::{child, text_of};
use crate::domain::dependency::{IMPLICIT_MODULE, SwiftProjectLayout};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeKind, TypeRef, TypeShape};

/// A declared type.
#[derive(Debug)]
pub(super) struct Decl {
    pub module: String,
    pub file: String,
    pub qualified: String,
    pub kind: TypeKind,
    pub is_final: bool,
    pub is_abstract: bool,
    pub is_generic: bool,
}

#[derive(Debug)]
struct FileTypes {
    module: String,
    imports: Vec<String>,
    locals: Vec<String>,
}

/// The types of the files, linked to their supertypes.
#[derive(Debug)]
pub(super) struct Index {
    layout: SwiftProjectLayout,
    files: BTreeMap<String, FileTypes>,
    decls: Vec<Decl>,
    // A map in key order: `project_digest` prints the index, so its text must not change from run to run.
    by_key: BTreeMap<String, Vec<usize>>,
    supertypes: Vec<Vec<TypeRef>>,
}

/// What a declaration or an extension inherits from, before the index can resolve it.
struct Inherits {
    target: Target,
    file: String,
    scope: String,
    types: Vec<Vec<String>>,
}

enum Target {
    Declared(usize),
    Extended(Vec<String>),
}

fn key(module: &str, qualified: &str) -> String {
    format!("{module}|{qualified}")
}

/// Building the index.
impl Index {
    /// The index of `trees` by path.
    pub(super) fn build(layout: SwiftProjectLayout, trees: &BTreeMap<String, SyntaxNode>) -> Self {
        let mut index = Self { layout, files: BTreeMap::new(), decls: Vec::new(), by_key: BTreeMap::new(), supertypes: Vec::new() };
        let mut inherits = Vec::new();
        for (path, tree) in trees {
            let visits = syntax::visits(tree);
            let module = index.layout.module_of(path);
            index.files.insert(path.clone(), file_types(&module, &visits));
            for visit in &visits {
                index.collect(path, &module, visit, &mut inherits);
            }
        }
        for (position, decl) in index.decls.iter().enumerate() {
            index.by_key.entry(key(&decl.module, &decl.qualified)).or_default().push(position);
        }
        index.supertypes = vec![Vec::new(); index.decls.len()];
        // A type's own clause comes before what its extensions add, as `SwiftSupertypes.link` adds them.
        inherits.sort_by_key(|link| matches!(link.target, Target::Extended(_)));
        for link in inherits {
            let target = match &link.target {
                Target::Declared(position) => Some(*position),
                Target::Extended(path) => index.resolve(&link.file, &link.scope, path),
            };
            if let Some(target) = target {
                let refs: Vec<TypeRef> = link
                    .types
                    .iter()
                    .filter_map(|path| index.resolve(&link.file, &link.scope, path))
                    .map(|decl| index.plain_ref(decl))
                    .collect();
                index.supertypes[target].extend(refs);
            }
        }
        index
    }

    fn collect(&mut self, file: &str, module: &str, visit: &Visit<'_>, inherits: &mut Vec<Inherits>) {
        let node = visit.node;
        let types = || inherited_types(node).into_iter().map(path_of).collect();
        if is_type_declaration(&node.kind)
            && !visit.local
            && !visit.in_extension
            && let Some(name) = name_of(node)
        {
            self.decls.push(declared(file, module, &visit.scope, node, &name));
            let target = Target::Declared(self.decls.len() - 1);
            inherits.push(Inherits { target, file: file.to_owned(), scope: visit.scope.clone(), types: types() });
        }
        if node.kind == "extension_declaration" && !visit.local
            && let Some(extended) = child(node, syntax::TYPE_IDENTIFIER)
        {
            inherits.push(Inherits { target: Target::Extended(path_of(extended)), file: file.to_owned(), scope: visit.scope.clone(), types: types() });
        }
    }

    /// Whether the index holds the file at `path`.
    pub(super) fn has(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }

    pub(super) fn decl(&self, position: usize) -> &Decl {
        &self.decls[position]
    }
}

/// Resolving type names to declarations.
impl Index {
    /// The type that the dotted `path` names in `scope` of `file`, when exactly one does.
    pub(super) fn resolve(&self, file: &str, scope: &str, path: &[String]) -> Option<usize> {
        let info = self.files.get(file)?;
        let first = path.first()?;
        if info.locals.contains(first) {
            return None;
        }
        let mut head = self.resolve_head(info, scope, first);
        for segment in &path[1..] {
            head = head.and_then(|decl| {
                let decl = &self.decls[decl];
                self.unique(&decl.module, &format!("{}.{segment}", decl.qualified))
            });
        }
        head
    }

    /// The type `qualified` declared in `file` itself.
    pub(super) fn declared_at(&self, file: &str, qualified: &str) -> Option<usize> {
        let info = self.files.get(file)?;
        self.unique(&info.module, qualified).filter(|decl| self.decls[*decl].file == file)
    }

    fn resolve_head(&self, info: &FileTypes, scope: &str, first: &str) -> Option<usize> {
        if let Some(found) = enclosing_names(scope, first).iter().find_map(|candidate| self.unique(&info.module, candidate)) {
            return Some(found);
        }
        let imported: Vec<usize> = info
            .imports
            .iter()
            .filter(|module| self.layout.declares(module))
            .filter_map(|module| self.unique(module, first))
            .collect();
        match imported[..] {
            [only] => Some(only),
            _ => None,
        }
    }

    fn unique(&self, module: &str, qualified: &str) -> Option<usize> {
        match self.by_key.get(&key(module, qualified)).map(Vec::as_slice) {
            Some([only]) => Some(*only),
            _ => None,
        }
    }
}

/// The shape and reference of an indexed type.
impl Index {
    pub(super) fn shape_of(&self, position: usize) -> TypeShape {
        let decl = &self.decls[position];
        TypeShape { kind: decl.kind, is_abstract: decl.is_abstract, is_final: decl.is_final, is_sealed: false, supertypes: self.supertypes[position].clone() }
    }

    /// The name a type reference gives the type: qualified by its module unless implicit.
    pub(super) fn ref_name(&self, position: usize) -> String {
        let decl = &self.decls[position];
        if decl.module == IMPLICIT_MODULE { decl.qualified.clone() } else { format!("{}.{}", decl.module, decl.qualified) }
    }

    pub(super) fn plain_ref(&self, position: usize) -> TypeRef {
        TypeRef { name: self.ref_name(position), arguments: Vec::new(), array_depth: 0, primitive: false }
    }
}

fn file_types(module: &str, visits: &[Visit<'_>]) -> FileTypes {
    let mut imports = Vec::new();
    let mut locals = Vec::new();
    for visit in visits {
        if visit.local && is_type_declaration(&visit.node.kind) {
            locals.extend(name_of(visit.node));
        }
        if visit.node.kind == "import_declaration" {
            let identifier = child(visit.node, "import_path").and_then(|path| child(path, "import_path_identifier"));
            imports.extend(identifier.map(text_of));
        }
    }
    FileTypes { module: module.to_owned(), imports, locals }
}

fn declared(file: &str, module: &str, scope: &str, node: &SyntaxNode, name: &str) -> Decl {
    let generic = has_child(node, "generic_parameter_clause");
    let (kind, is_final, is_abstract, is_generic) = match node.kind.as_str() {
        "struct_declaration" => (TypeKind::Class, true, false, generic),
        "enum_declaration" => (TypeKind::Enum, true, false, generic),
        "protocol_declaration" => (TypeKind::Interface, false, true, false),
        _ => (TypeKind::Class, has_child(node, "'final'"), false, generic),
    };
    Decl { module: module.to_owned(), file: file.to_owned(), qualified: syntax::qualify(scope, name), kind, is_final, is_abstract, is_generic }
}
