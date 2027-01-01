//! The types every Swift file of a project declares, by module, linked to their supertypes, as
//! `SwiftTypeIndex`, `SwiftTypeDeclarations` and `SwiftSupertypes` collect them.
use super::declared::{Declarations, DeclaredType, Inherits, Target};
use super::syntax::enclosing_names;
use crate::domain::dependency::{IMPLICIT_MODULE, SwiftProjectLayout};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use ward_analysis_api::domain::types::{TypeRef, TypeShape};

/// A declared type and where it is declared.
#[derive(Debug)]
pub(super) struct Decl {
    pub module: String,
    pub file: String,
    pub ty: DeclaredType,
}

#[derive(Debug)]
struct FileTypes {
    module: String,
    declared: Declarations,
}

/// The types of the files, linked to their supertypes.
#[derive(Debug)]
pub(super) struct Index {
    layout: SwiftProjectLayout,
    files: BTreeMap<String, FileTypes>,
    decls: Vec<Decl>,
    by_key: BTreeMap<String, Vec<usize>>,
    supertypes: Vec<Vec<TypeRef>>,
}

fn key(module: &str, qualified: &str) -> String {
    format!("{module}|{qualified}")
}

/// Building the index.
impl Index {
    /// The index of what each file declares, by path.
    pub(super) fn build(layout: SwiftProjectLayout, declared: BTreeMap<String, Declarations>) -> Self {
        let mut index = Self { layout, files: BTreeMap::new(), decls: Vec::new(), by_key: BTreeMap::new(), supertypes: Vec::new() };
        let mut firsts = BTreeMap::new();
        for (path, declared) in declared {
            let module = index.layout.module_of(&path);
            firsts.insert(path.clone(), index.decls.len());
            for ty in &declared.types {
                index.by_key.entry(key(&module, &ty.qualified)).or_default().push(index.decls.len());
                index.decls.push(Decl { module: module.clone(), file: path.clone(), ty: ty.clone() });
            }
            index.files.insert(path, FileTypes { module, declared });
        }
        index.supertypes = index.linked(&firsts);
        index
    }

    /// The supertypes of each type; `firsts` is the position of the first type of each file.
    fn linked(&self, firsts: &BTreeMap<String, usize>) -> Vec<Vec<TypeRef>> {
        let mut supertypes = vec![Vec::new(); self.decls.len()];
        let mut links: Vec<(&String, &Inherits)> = self.files.iter().flat_map(|(path, file)| file.declared.inherits.iter().map(move |link| (path, link))).collect();
        // A type's own clause comes before what its extensions add, as `SwiftSupertypes.link` adds them.
        links.sort_by_key(|(_, link)| matches!(link.target, Target::Extended(_)));
        for (path, link) in links {
            let target = match &link.target {
                Target::Declared(position) => Some(firsts[path] + position),
                Target::Extended(extended) => self.resolve(path, &link.scope, extended),
            };
            if let Some(target) = target {
                let refs = link.types.iter().filter_map(|named| self.resolve(path, &link.scope, named)).map(|decl| self.plain_ref(decl));
                supertypes[target].extend(refs);
            }
        }
        supertypes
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
        if info.declared.locals.contains(first) {
            return None;
        }
        let mut head = self.resolve_head(info, scope, first);
        for segment in &path[1..] {
            head = head.and_then(|decl| {
                let decl = &self.decls[decl];
                self.unique(&decl.module, &format!("{}.{segment}", decl.ty.qualified))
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
            .declared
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
        TypeShape { kind: decl.ty.kind, is_abstract: decl.ty.is_abstract, is_final: decl.ty.is_final, is_sealed: false, supertypes: self.supertypes[position].clone() }
    }

    /// The name a type reference gives the type: qualified by its module unless implicit.
    pub(super) fn ref_name(&self, position: usize) -> String {
        let decl = &self.decls[position];
        if decl.module == IMPLICIT_MODULE { decl.ty.qualified.clone() } else { format!("{}.{}", decl.module, decl.ty.qualified) }
    }

    pub(super) fn plain_ref(&self, position: usize) -> TypeRef {
        TypeRef { name: self.ref_name(position), arguments: Vec::new(), array_depth: 0, primitive: false }
    }
}

/// What a file reads of the others.
impl Index {
    /// Everything the facts of `file` read from the index, as text: what each name it asks about
    /// resolves to, and the shape of each type it declares. A name that resolves to nothing is
    /// left out, so a file no other file concerns reads nothing.
    pub(super) fn reads_of(&self, file: &str) -> String {
        let mut read = String::new();
        let Some(info) = self.files.get(file) else { return read };
        let own = info.declared.types.iter().filter_map(|ty| self.declared_at(file, &ty.qualified).map(|decl| ("", std::slice::from_ref(&ty.qualified), decl)));
        let asked = info.declared.asked.iter().filter_map(|(scope, path)| self.resolve(file, scope, path).map(|decl| (scope.as_str(), path.as_slice(), decl)));
        for (scope, path, decl) in own.chain(asked) {
            // A `String` takes every write.
            let _ = write!(read, "{:?};", (scope, path, self.ref_name(decl), self.decls[decl].ty.is_generic, self.shape_of(decl)));
        }
        read
    }
}
