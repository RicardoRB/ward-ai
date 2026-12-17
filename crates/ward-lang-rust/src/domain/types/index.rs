//! The items every Rust file of a project declares at file level, by file, and how a name in a
//! file reaches one: declared in the file, or imported by a `use` of a path that the project's
//! crates and modules resolve. A name that is neither is unknown, never guessed.
use super::lower::{self, Scope};
use super::std_table::{PRELUDE_TYPES, STD_TYPES, is_primitive, plain};
use crate::domain::dependency::RustProjectLayout;
use crate::domain::trees::{all, child, children, find, name, text};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::TypeRef;

pub(super) type ItemId = usize;

/// The signature of a function or method.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct FnSig {
    pub params: Vec<Option<TypeRef>>,
    pub has_self: bool,
    /// The declared return type; `()` when none is written; unknown when it names a generic.
    pub ret: Option<TypeRef>,
    /// The `async` and `unsafe` qualifiers the function declares, in that order.
    pub qualifiers: Vec<&'static str>,
    pub must_use: bool,
}

/// A field of a struct, by name (or position for a tuple struct).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Field {
    pub name: String,
    pub ty: Option<TypeRef>,
    /// Whether the field is `pub` without a restriction.
    pub public: bool,
}

/// How a variant of an enum holds its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Unit,
    Tuple,
    Struct,
}

/// What a declared item is.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Kind {
    Struct { fields: Vec<Field>, tuple: bool, non_exhaustive: bool },
    Enum { variants: Vec<(String, Shape)> },
    Trait,
    Function(FnSig),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Item {
    pub file: String,
    pub name: String,
    /// The name its `TypeRef` carries: the module, then the item.
    pub key: String,
    pub kind: Kind,
    pub must_use: bool,
}

#[derive(Debug, Default)]
pub(super) struct FileNames {
    module: Option<String>,
    /// Every name the file declares at file level, of any kind.
    declared: BTreeSet<String>,
    items: BTreeMap<String, ItemId>,
    /// The local name of each `use`, to the path it imports.
    uses: BTreeMap<String, Vec<String>>,
    /// Whether a glob import of something other than the standard library may bring any name.
    project_glob: bool,
}

/// What a name resolves to.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Resolved {
    Std(String),
    Item(ItemId),
    /// A path into a crate the project does not contain, as written after the imports are expanded.
    External(Vec<String>),
    /// A path into the standard library that is not one of the types the table lists.
    StdPath(Vec<String>),
    Unknown,
}

/// The items of the project and the names of each file.
#[derive(Debug)]
pub(super) struct Index {
    layout: RustProjectLayout,
    files: BTreeMap<String, FileNames>,
    pub items: Vec<Item>,
    methods: BTreeMap<(ItemId, String), Option<FnSig>>,
    modules: BTreeMap<String, String>,
}

fn is_attribute(node: &SyntaxNode, wanted: &str) -> bool {
    node.kind == "outerAttribute" && find(node, "attr").is_some_and(|attr| text(attr).starts_with(wanted))
}

fn has_attribute(item: &SyntaxNode, wanted: &str) -> bool {
    item.children.iter().any(|sibling| is_attribute(sibling, wanted))
}

/// One declaration to lower once every file's names are known.
struct Pending<'a> {
    id: ItemId,
    node: &'a SyntaxNode,
    must_use: bool,
    non_exhaustive: bool,
}

/// A method block to read once every file's names are known.
struct Impl<'a> {
    file: &'a str,
    node: &'a SyntaxNode,
}

/// What the first pass leaves for the second.
#[derive(Default)]
struct Collected<'a> {
    pending: Vec<Pending<'a>>,
    impls: Vec<Impl<'a>>,
}

/// The file the first pass reads.
struct At<'a> {
    path: &'a str,
    module: Option<String>,
}

impl Index {
    /// The index of `trees` by path.
    pub(super) fn build(layout: RustProjectLayout, trees: &BTreeMap<String, SyntaxNode>) -> Self {
        let mut index = Self { layout, files: BTreeMap::new(), items: Vec::new(), methods: BTreeMap::new(), modules: BTreeMap::new() };
        let mut found = Collected::default();
        for (path, tree) in trees {
            index.collect(path, tree, &mut found);
        }
        let kinds: Vec<(ItemId, Kind)> = found.pending.iter().map(|declared| (declared.id, index.lower_item(declared))).collect();
        for (id, kind) in kinds {
            index.items[id].kind = kind;
        }
        for declared in &found.pending {
            index.items[declared.id].must_use = declared.must_use;
        }
        for block in &found.impls {
            index.read_impl(block);
        }
        index
    }

    fn collect<'a>(&mut self, path: &'a str, tree: &'a SyntaxNode, found: &mut Collected<'a>) {
        let module = self.layout.module_of(path).map(|module| module.name());
        if let Some(key) = &module {
            self.modules.entry(key.clone()).or_insert_with(|| path.to_owned());
        }
        let at = At { path, module: module.clone() };
        let mut names = FileNames { module: module.clone(), ..FileNames::default() };
        for item in children(tree, "item") {
            let Some(visible) = child(item, "visItem") else { continue };
            for declaration in &visible.children {
                self.declare(&at, item, declaration, &mut names, found);
            }
        }
        self.files.insert(path.to_owned(), names);
    }

    fn declare<'a>(&mut self, at: &At<'a>, item: &SyntaxNode, declaration: &'a SyntaxNode, names: &mut FileNames, found: &mut Collected<'a>) {
        match declaration.kind.as_str() {
            "useDeclaration" => read_use(declaration, names),
            "implementation" => found.impls.push(Impl { file: at.path, node: declaration }),
            "struct_" | "enumeration" | "trait_" | "function_" => {
                let Some(item_name) = declared_name(declaration) else { return };
                names.declared.insert(item_name.clone());
                let key = format!("{}::{item_name}", at.module.as_deref().unwrap_or(at.path));
                let id = self.items.len();
                // The kind is filled in by the second pass, which can resolve every name.
                self.items.push(Item { file: at.path.to_owned(), name: item_name.clone(), key, kind: Kind::Trait, must_use: false });
                names.items.insert(item_name, id);
                found.pending.push(Pending { id, node: declaration, must_use: has_attribute(item, "must_use"), non_exhaustive: has_attribute(item, "non_exhaustive") });
            }
            _ => {
                if let Some(other) = declared_name(declaration) {
                    names.declared.insert(other);
                }
            }
        }
    }

    fn lower_item(&self, declared: &Pending<'_>) -> Kind {
        let declaration = declared.node;
        let file = &self.items[declared.id].file;
        let scope = Scope::new(file, generics_of(declaration), None);
        match declaration.kind.as_str() {
            "struct_" => self.lower_struct(declaration, &scope, declared.non_exhaustive),
            "enumeration" => Kind::Enum { variants: all(declaration, "enumItem").iter().filter_map(|variant| Some((name(child(variant, "identifier")?), shape_of(variant)))).collect() },
            "function_" => Kind::Function(FnSig { must_use: declared.must_use, ..self.signature(declaration, &scope) }),
            _ => Kind::Trait,
        }
    }

    fn lower_struct(&self, declaration: &SyntaxNode, scope: &Scope<'_>, non_exhaustive: bool) -> Kind {
        let tuple = find(declaration, "tupleStruct").is_some();
        let fields = all(declaration, "structField").into_iter().chain(all(declaration, "tupleField")).enumerate().map(|(position, field)| {
            let label = child(field, "identifier").map_or_else(|| position.to_string(), name);
            let public = child(field, "visibility").is_some_and(|visibility| text(visibility) == "pub");
            Field { name: label, ty: child(field, "type_").and_then(|ty| lower::lower(self, ty, scope)), public }
        });
        Kind::Struct { fields: fields.collect(), tuple, non_exhaustive }
    }

    /// The signature of `function`, written in `scope`.
    pub(super) fn signature(&self, function: &SyntaxNode, scope: &Scope<'_>) -> FnSig {
        let params = find(function, "functionParameters");
        let typed: Vec<Option<TypeRef>> = params.map(|list| all(list, "functionParam").into_iter().map(|param| find(param, "type_").and_then(|ty| lower::lower(self, ty, scope))).collect()).unwrap_or_default();
        let qualifiers: Vec<String> = child(function, "functionQualifiers").map(|q| q.children.iter().map(text).collect()).unwrap_or_default();
        let ret = child(function, "functionReturnType").map_or_else(|| Some(plain("()")), |ret| child(ret, "type_").and_then(|ty| lower::lower(self, ty, scope)));
        FnSig { params: typed, has_self: params.is_some_and(|list| child(list, "selfParam").is_some()), ret, qualifiers: ["async", "unsafe"].into_iter().filter(|word| qualifiers.iter().any(|q| q == word)).collect(), must_use: false }
    }

    fn read_impl(&mut self, block: &Impl<'_>) {
        let Some(inherent) = child(block.node, "inherentImpl") else { return };
        let Some(self_type) = child(inherent, "type_") else { return };
        let generics = generics_of(inherent);
        let Some(owner) = lower::lower(self, self_type, &Scope::new(block.file, generics.clone(), None)) else { return };
        let Some(id) = self.item_of_key(&owner.name) else { return };
        let found: Vec<(String, FnSig)> = children(inherent, "associatedItem")
            .filter_map(|associated| {
                let function = child(associated, "function_")?;
                let all_generics = generics.iter().cloned().chain(generics_of(function)).collect();
                let scope = Scope::new(block.file, all_generics, Some(owner.clone()));
                let sig = FnSig { must_use: has_attribute(associated, "must_use"), ..self.signature(function, &scope) };
                Some((child(function, "identifier").map(name)?, sig))
            })
            .collect();
        for (method, sig) in found {
            // Two methods of one name on one type, in different blocks, are told apart by their bounds.
            let slot = self.methods.entry((id, method)).or_insert_with(|| Some(sig.clone()));
            if slot.as_ref().is_some_and(|known| *known != sig) {
                *slot = None;
            }
        }
    }

    /// The inherent method `method` of the item `owner`, when it has exactly one.
    pub(super) fn method(&self, owner: ItemId, method: &str) -> Option<&FnSig> {
        self.methods.get(&(owner, method.to_owned()))?.as_ref()
    }

    /// The item whose `TypeRef` name is `key`.
    pub(super) fn item_of_key(&self, key: &str) -> Option<ItemId> {
        self.items.iter().position(|item| item.key == key)
    }

    /// What `path`, written in `file`, names.
    pub(super) fn resolve(&self, file: &str, path: &[String]) -> Resolved {
        let Some(names) = self.files.get(file) else { return Resolved::Unknown };
        let Some(first) = path.first() else { return Resolved::Unknown };
        if path.len() == 1 {
            return self.resolve_single(names, first);
        }
        match names.uses.get(first) {
            Some(prefix) => self.resolve_absolute(names, &[prefix.as_slice(), &path[1..]].concat()),
            None if self.is_child_module(names, first) => self.resolve_absolute(names, &[&["self".to_owned()], path].concat()),
            None if names.declared.contains(first) => Resolved::Unknown,
            None => self.resolve_absolute(names, path),
        }
    }

    /// Whether `name` is declared, imported and glob-shadowed nowhere in `file`, so a prelude name is the prelude's.
    pub(super) fn is_free(&self, file: &str, name: &str) -> bool {
        self.files.get(file).is_some_and(|names| !names.declared.contains(name) && !names.uses.contains_key(name) && !names.project_glob)
    }

    fn resolve_single(&self, names: &FileNames, name: &str) -> Resolved {
        if let Some(id) = names.items.get(name) {
            return Resolved::Item(*id);
        }
        if let Some(path) = names.uses.get(name) {
            return self.resolve_absolute(names, path);
        }
        if names.declared.contains(name) || names.project_glob && !is_primitive(name) {
            return Resolved::Unknown;
        }
        if is_primitive(name) || PRELUDE_TYPES.contains(&name) {
            return Resolved::Std(name.to_owned());
        }
        Resolved::Unknown
    }

    fn resolve_absolute(&self, names: &FileNames, path: &[String]) -> Resolved {
        let (Some(first), Some(last)) = (path.first(), path.last()) else { return Resolved::Unknown };
        if matches!(first.as_str(), "std" | "core" | "alloc") {
            return match path.len() {
                1 => Resolved::Unknown,
                _ if STD_TYPES.contains(&last.as_str()) => Resolved::Std(last.clone()),
                _ => Resolved::StdPath(path.to_vec()),
            };
        }
        if !matches!(first.as_str(), "crate" | "self" | "super") && !self.layout_has_crate(first) {
            return if path.len() > 1 { Resolved::External(path.to_vec()) } else { Resolved::Unknown };
        }
        let Some(own) = names.module.as_deref() else { return Resolved::Unknown };
        let Some(target) = self.module_path(own, path) else { return Resolved::Unknown };
        self.item_in(&target.0, &target.1, 0)
    }

    /// The module key and item name that `path` names from the module `own`.
    fn module_path(&self, own: &str, path: &[String]) -> Option<(String, String)> {
        let mut segments: Vec<String> = own.split("::").map(str::to_owned).collect();
        let mut rest = path;
        match path.first()?.as_str() {
            "crate" => {
                segments.truncate(1);
                rest = &path[1..];
            }
            "self" => rest = &path[1..],
            "super" => {
                while rest.first().is_some_and(|s| s == "super") {
                    if segments.len() < 2 {
                        return None;
                    }
                    segments.pop();
                    rest = &rest[1..];
                }
            }
            other if self.layout_has_crate(other) => {
                segments = vec![other.to_owned()];
                rest = &path[1..];
            }
            _ => return None,
        }
        let (last, modules) = rest.split_last()?;
        segments.extend(modules.iter().cloned());
        Some((segments.join("::"), last.clone()))
    }

    /// Whether `name` is a module the file's own module declares, which a relative path starts from.
    fn is_child_module(&self, names: &FileNames, name: &str) -> bool {
        names.module.as_deref().is_some_and(|own| self.modules.contains_key(&format!("{own}::{name}")))
    }

    fn layout_has_crate(&self, candidate: &str) -> bool {
        self.modules.keys().any(|key| key.split("::").next() == Some(candidate))
    }

    /// The item `name` of the module `module`, following a re-export of the module up to four times.
    fn item_in(&self, module: &str, name: &str, hops: usize) -> Resolved {
        let Some(file) = self.modules.get(module) else { return Resolved::Unknown };
        let Some(names) = self.files.get(file) else { return Resolved::Unknown };
        if let Some(id) = names.items.get(name) {
            return Resolved::Item(*id);
        }
        match names.uses.get(name) {
            Some(path) if hops < 4 => match self.module_path(module, path) {
                Some((next, last)) => self.item_in(&next, &last, hops + 1),
                None => Resolved::Unknown,
            },
            _ => Resolved::Unknown,
        }
    }
}

fn shape_of(variant: &SyntaxNode) -> Shape {
    if find(variant, "enumItemTuple").is_some() {
        Shape::Tuple
    } else if find(variant, "enumItemStruct").is_some() {
        Shape::Struct
    } else {
        Shape::Unit
    }
}

fn declared_name(declaration: &SyntaxNode) -> Option<String> {
    let direct = child(declaration, "identifier");
    let named = direct.or_else(|| declaration.children.iter().find_map(|c| child(c, "identifier")));
    named.map(name)
}

/// The names of the generic parameters of `node`.
pub(super) fn generics_of(node: &SyntaxNode) -> BTreeSet<String> {
    child(node, "genericParams").map(|params| all(params, "typeParam").into_iter().chain(all(params, "constParam")).filter_map(|p| child(p, "identifier")).map(name).collect()).unwrap_or_default()
}

fn read_use(declaration: &SyntaxNode, names: &mut FileNames) {
    if let Some(tree) = child(declaration, "useTree") {
        flatten(tree, &[], names);
    }
}

fn flatten(tree: &SyntaxNode, prefix: &[String], names: &mut FileNames) {
    let mut path: Vec<String> = prefix.to_vec();
    if let Some(simple) = child(tree, "simplePath") {
        path.extend(children(simple, "simplePathSegment").map(text));
    }
    let nested: Vec<&SyntaxNode> = children(tree, "useTree").collect();
    if !nested.is_empty() {
        nested.iter().for_each(|inner| flatten(inner, &path, names));
        return;
    }
    if tree.children.iter().any(|c| c.kind == "'*'") {
        names.project_glob |= !matches!(path.first().map(String::as_str), Some("std" | "core" | "alloc"));
        return;
    }
    let local = child(tree, "identifier").map(name).or_else(|| path.last().cloned());
    match (local, path.last().map(String::as_str)) {
        (Some(_), Some("self")) => {
            path.pop();
            if let Some(last) = path.last().cloned() {
                names.uses.insert(last, path);
            }
        }
        (Some(local), Some(_)) if local != "_" => {
            names.uses.insert(local, path);
        }
        _ => {}
    }
}
