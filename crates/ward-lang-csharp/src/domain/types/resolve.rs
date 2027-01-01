//! The project table and the lookup of a written type name in the scope of a declaration, by the
//! rules of C#: enclosing types and what they inherit, then each enclosing namespace with its
//! usings, innermost first. A name that is not a type the project declares is not resolved.

use super::bcl::{self, Framework};
use super::expr::{Head, Segment, TypeExpr};
use super::model::{Decl, Level, Library, Member, MemberKind, Part, Using, join, key};
use super::read::Declared;
use super::usage::Usage;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{OnceLock, Mutex};
use ward_analysis_api::domain::types::{TypeInstances, TypeKind, TypeReach, TypeRef};

/// A resolved type: how it is named, and the declaration when the project declares it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Typed {
    pub ty: TypeRef,
    pub decl: Option<String>,
}

/// Where a name is looked up.
pub(super) struct Where<'a> {
    pub levels: &'a [Level],
    /// The enclosing types, outermost first.
    pub outer: &'a [String],
    /// The type that declares the code, when a member of it is looked at.
    pub own: Option<&'a str>,
    pub type_params: &'a [String],
    pub method_params: &'a [String],
}

/// The types the written type parameters stand for.
pub(super) type Bindings<'a> = &'a [(String, Typed)];

#[derive(Debug, Clone, PartialEq, Eq)]
enum Found {
    Type(String),
    Namespace(String),
}

/// What the aliases and namespaces of some usings give for a name.
enum Lookup {
    /// One thing.
    Found(Found),
    /// Nothing.
    Missing,
    /// Not settled: an alias gives a type the project does not declare, or several things match.
    Unsettled,
}

/// How much a project's index holds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct IndexCounts {
    pub files: usize,
    /// The types the project declares.
    pub types: usize,
    /// The library types the framework table gives.
    pub library_types: usize,
    pub parts: usize,
    pub unresolved_bases: usize,
    /// The types that the declarations of the project write as a base, a member type or a
    /// parameter type, by whether they name a type that is known.
    pub resolved_references: usize,
    pub unresolved_references: usize,
}

/// The types of the project.
#[derive(Debug, Default)]
pub(super) struct Index {
    pub(super) types: BTreeMap<String, Decl>,
    namespaces: BTreeSet<String>,
    /// The chains of types asked for, by declaration and arguments.
    pub(super) chains: Mutex<HashMap<String, Option<Vec<Typed>>>>,
    /// The static classes that declare extension methods.
    pub(super) extensions: Vec<String>,
    /// The names of the `const` fields the project declares.
    constants: BTreeSet<String>,
    /// The namespaces of the library table, which lists only some of their types.
    library_namespaces: BTreeSet<String>,
    /// Those of them that the shared .NET libraries have, and not only a NuGet package or .NET Framework.
    framework_namespaces: BTreeSet<String>,
    /// The type names of the library namespaces the table lists in full.
    names: BTreeMap<String, BTreeSet<String>>,
    framework: Framework,
    global_usings: Vec<Using>,
    sites: BTreeMap<(String, usize), (String, usize)>,
    usage: Usage,
    /// The keys of the project types that another project type derives from.
    bases: BTreeSet<String>,
    /// The last names of the bases of project types that no declaration answers.
    unresolved_bases: BTreeSet<String>,
    /// The names of the members that some project type declares with a query type.
    pub(super) query_members: OnceLock<BTreeSet<String>>,
}

impl Index {
    pub fn build(declared: Declared, framework: Framework) -> Self {
        let library = bcl::load(framework);
        let mut types = declared.types;
        for (type_key, decl) in library.types {
            types.entry(type_key).or_insert(decl);
        }
        let mut index = Self {
            types,
            chains: Mutex::new(HashMap::new()),
            extensions: Vec::new(),
            constants: BTreeSet::new(),
            namespaces: declared.namespaces,
            library_namespaces: library.namespaces,
            framework_namespaces: library.framework_namespaces,
            names: library.names,
            framework,
            global_usings: declared.global_usings,
            sites: declared.sites,
            usage: declared.usage,
            bases: BTreeSet::new(),
            unresolved_bases: BTreeSet::new(),
            query_members: OnceLock::new(),
        };
        index.extensions = index.types.iter().filter(|(_, decl)| decl.parts.iter().any(|part| part.members.iter().any(|m| m.params.first().is_some_and(|p| p.is_this)))).map(|(k, _)| k.clone()).collect();
        index.constants = index.types.values().flat_map(|decl| decl.parts.iter().flat_map(|part| part.members.iter())).filter(|member| member.mods.contains("const")).map(|member| member.name.clone()).collect();
        // Twice: a base can be a nested type that another base declares.
        for _ in 0..2 {
            let resolved: Vec<(String, Vec<Option<String>>)> = index.types.iter().map(|(name, decl)| (name.clone(), index.bases_of(decl))).collect();
            for (name, bases) in resolved {
                if let Some(decl) = index.types.get_mut(&name) {
                    decl.bases = bases;
                }
            }
        }
        index.read_bases();
        index
    }

    fn read_bases(&mut self) {
        let project = || self.types.values().filter(|decl| decl.library == Library::Project);
        let bases = project().flat_map(|decl| decl.bases.iter().flatten().cloned()).collect();
        let unresolved = project().filter(|decl| decl.has_unresolved_base()).flat_map(|decl| decl.parts.iter().flat_map(|part| part.bases.iter().flatten())).filter_map(|written| written.last_name().map(str::to_owned)).collect();
        self.bases = bases;
        self.unresolved_bases = unresolved;
    }

    fn bases_of(&self, decl: &Decl) -> Vec<Option<String>> {
        let mut bases: Vec<Option<String>> = Vec::new();
        for part in &decl.parts {
            let at = Where { levels: &part.levels, outer: &part.outer, own: None, type_params: &part.type_params, method_params: &[] };
            let identity = Self::identity(decl, part, &[]);
            for base in &part.bases {
                let found = base.as_ref().and_then(|written| self.resolve_with(written, &at, &identity)).and_then(|typed| typed.decl);
                if found.is_none() || !bases.contains(&found) {
                    bases.push(found);
                }
            }
        }
        bases
    }

    /// A digest of everything another file can read: the declarations of the project, the global
    /// usings and the framework the library types are taken from.
    pub fn digest(&self) -> String {
        let own: BTreeMap<&String, &Decl> = self.types.iter().filter(|(_, decl)| decl.library == Library::Project).collect();
        format!("{own:?}|{:?}|{:?}|{:?}|{:?}", self.namespaces, self.global_usings, self.framework, self.usage)
    }

    /// The type parameters of a library declaration stand for themselves; a project declaration
    /// binds nothing.
    pub fn identity(decl: &Decl, part: &Part, method_params: &[String]) -> Vec<(String, Typed)> {
        if decl.library == Library::Project {
            return Vec::new();
        }
        part.type_params.iter().chain(method_params).map(|name| (name.clone(), Typed { ty: named(name), decl: None })).collect()
    }

    /// Whether the project declares a `const` field called `name`.
    pub fn has_constant(&self, name: &str) -> bool {
        self.constants.contains(name)
    }

    pub fn framework(&self) -> Framework {
        self.framework
    }

    pub fn global_usings(&self) -> &[Using] {
        &self.global_usings
    }
}

/// Looking declarations and namespaces up.
impl Index {
    pub fn is_namespace(&self, namespace: &str) -> bool {
        self.namespaces.contains(namespace) || self.library_namespaces.contains(namespace)
    }

    /// Whether every type name of the namespace is known, so that a name it lacks is not its.
    fn settled(&self, namespace: &str) -> bool {
        self.namespaces.contains(namespace) || self.names.contains_key(namespace)
    }

    pub fn decl(&self, key: &str) -> Option<&Decl> {
        self.types.get(key)
    }

    /// The type and part declared at `offset` of `file`.
    pub fn site(&self, file: &str, offset: usize) -> Option<(&str, &Decl, &Part)> {
        let (key, at) = self.sites.get(&(file.to_owned(), offset))?;
        let decl = self.types.get(key)?;
        Some((key, decl, decl.parts.get(*at)?))
    }

    /// What the index holds, as counts: files with a declaration, declared types, their parts, and
    /// the library types known, and the base names of project types that no declaration answers.
    pub fn counts(&self) -> IndexCounts {
        let (resolved_references, unresolved_references) = self.references();
        IndexCounts { resolved_references, unresolved_references, ..self.sizes() }
    }

    /// The counts that cost no resolving: all but those of the references, which stay 0.
    pub fn sizes(&self) -> IndexCounts {
        let files: BTreeSet<&str> = self.sites.keys().map(|(path, _)| path.as_str()).collect();
        let types = self.types.values().filter(|decl| decl.library == Library::Project).count();
        IndexCounts { files: files.len(), types, library_types: self.types.len() - types, parts: self.sites.len(), unresolved_bases: self.unresolved_bases.len(), resolved_references: 0, unresolved_references: 0 }
    }

    /// How many of the written type references of the project's declarations resolve, and how
    /// many do not.
    pub fn references(&self) -> (usize, usize) {
        let mut counted = (0, 0);
        let project = self.types.iter().filter(|(_, decl)| decl.library == Library::Project);
        for (key, part) in project.flat_map(|(key, decl)| decl.parts.iter().map(move |part| (key, part))) {
            let mut count = |written: &TypeExpr, method_params: &[String]| {
                let at = Where { levels: &part.levels, outer: &part.outer, own: Some(key), type_params: &part.type_params, method_params };
                if self.resolve(written, &at).is_some() || matches!(&written.head, Head::Path(path) if path.len() == 1 && at.type_params.iter().chain(method_params).any(|p| *p == path[0].name)) {
                    counted.0 += 1;
                } else {
                    counted.1 += 1;
                }
            };
            part.bases.iter().flatten().for_each(|base| count(base, &[]));
            for member in &part.members {
                let written = member.ty.iter().chain(member.params.iter().filter_map(|parameter| parameter.ty.as_ref()));
                written.for_each(|written| count(written, &member.type_params));
            }
        }
        counted
    }

    pub fn has_file(&self, file: &str) -> bool {
        self.sites.range((file.to_owned(), 0)..).next().is_some_and(|((path, _), _)| path == file)
    }
}

/// Resolving a written type to a declaration.
impl Index {
    /// The type of `this` in the declaration `key`: none for a generic one.
    pub fn plain(&self, key: &str) -> Option<Typed> {
        let decl = self.types.get(key)?;
        (decl.arity == 0).then(|| Typed { ty: named(&decl.name), decl: Some(key.to_owned()) })
    }

    /// The type a written type names in `at`, or none when it is not known.
    pub fn resolve(&self, written: &TypeExpr, at: &Where<'_>) -> Option<Typed> {
        self.resolve_with(written, at, &[])
    }

    /// The same, with the type parameters of `bindings` standing for the types they are bound to.
    pub fn resolve_with(&self, written: &TypeExpr, at: &Where<'_>, bindings: Bindings<'_>) -> Option<Typed> {
        let base = match &written.head {
            Head::Keyword(name, primitive) => {
                let decl = self.types.contains_key(&key(name, 0)).then(|| key(name, 0));
                Typed { ty: TypeRef { name: (*name).to_owned(), arguments: Vec::new(), array_depth: 0, primitive: *primitive }, decl }
            }
            Head::Path(segments) => self.path(segments, at, bindings)?,
            Head::Tuple(elements) => {
                let typed = elements.iter().map(|(name, element)| Some((name.clone(), self.resolve_with(element, at, bindings)?)));
                tuple(typed.collect::<Option<Vec<_>>>()?)
            }
        };
        let value = base.ty.primitive || base.decl.as_ref().and_then(|k| self.types.get(k)).is_some_and(Decl::is_value_type);
        let base = if written.nullable && value {
            if base.ty.name == "void" {
                return None;
            }
            Typed { ty: TypeRef { name: "System.Nullable".to_owned(), arguments: vec![base.ty], array_depth: 0, primitive: false }, decl: None }
        } else {
            base
        };
        if written.arrays == 0 {
            return Some(base);
        }
        let mut ty = base.ty;
        ty.array_depth += written.arrays;
        Some(Typed { ty, decl: None })
    }

    fn path(&self, segments: &[Segment], at: &Where<'_>, bindings: Bindings<'_>) -> Option<Typed> {
        let first = segments.first()?;
        if let ([only], Some((_, bound))) = (segments, bindings.iter().find(|(name, _)| *name == first.name)) {
            return only.args.is_empty().then(|| bound.clone());
        }
        let shadowed = |name: &str| at.type_params.iter().chain(at.method_params).any(|p| p == name);
        if shadowed(&first.name) || segments[..segments.len() - 1].iter().any(|s| !s.args.is_empty()) {
            return None;
        }
        let mut found = self.first(first, segments.len() > 1, at)?;
        for segment in &segments[1..] {
            found = self.next(&found, segment)?;
        }
        let Found::Type(type_key) = found else { return None };
        let decl = self.types.get(&type_key)?;
        let last = segments.last()?;
        let arguments = last.args.iter().map(|arg| self.resolve_with(arg, at, bindings).map(|typed| typed.ty)).collect::<Option<Vec<_>>>()?;
        Some(Typed { ty: TypeRef { name: decl.name.clone(), arguments, array_depth: 0, primitive: false }, decl: Some(type_key) })
    }

    fn first(&self, segment: &Segment, more: bool, at: &Where<'_>) -> Option<Found> {
        let arity = segment.args.len();
        for owner in at.own.into_iter().chain(at.outer.iter().rev().map(String::as_str)) {
            if let Some(nested) = self.nested(owner, &segment.name, arity, &mut Vec::new()) {
                return Some(Found::Type(nested));
            }
        }
        let mut external_inside = false;
        for (depth, level) in at.levels.iter().enumerate().rev() {
            let candidate = join(&level.namespace, &segment.name);
            let found = if self.types.contains_key(&key(&candidate, arity)) {
                Some(Found::Type(key(&candidate, arity)))
            } else if more && self.is_namespace(&candidate) {
                Some(Found::Namespace(candidate))
            } else {
                None
            };
            let global = if depth == 0 { self.global_usings.as_slice() } else { &[] };
            let found = match found {
                Some(found) => Some(found),
                None => match self.through_usings(level.usings.iter().chain(global), segment, more, &level.namespace) {
                    Lookup::Unsettled => return None,
                    Lookup::Found(found) => Some(found),
                    Lookup::Missing => {
                        external_inside |= level.usings.iter().chain(global).any(|using| matches!(using, Using::Namespace(ns) if !self.settled(ns)));
                        None
                    }
                },
            };
            if let Some(found) = found {
                // A using of a namespace the project does not declare, inside the one that gave the name, may hold a type of that name.
                return (!external_inside).then_some(found);
            }
        }
        None
    }

    /// The name through the aliases and the namespaces of `usings`.
    fn through_usings<'u>(&self, usings: impl Iterator<Item = &'u Using>, segment: &Segment, more: bool, namespace: &str) -> Lookup {
        let arity = segment.args.len();
        let mut hits = Vec::new();
        for using in usings {
            match using {
                Using::Alias(name, target) if *name == segment.name => {
                    let Some(target) = target.as_ref() else { return Lookup::Unsettled };
                    let Head::Path(path) = &target.head else { return Lookup::Unsettled };
                    return self.rooted(path, namespace).map_or(Lookup::Unsettled, Lookup::Found);
                }
                Using::Namespace(ns) if self.is_namespace(ns) => {
                    let candidate = key(&join(ns, &segment.name), arity);
                    if self.types.contains_key(&candidate) {
                        push_new(&mut hits, Found::Type(candidate));
                    } else if more && self.is_namespace(&join(ns, &segment.name)) {
                        push_new(&mut hits, Found::Namespace(join(ns, &segment.name)));
                    } else if self.names.get(ns).is_some_and(|names| names.contains(&segment.name)) {
                        // The namespace has a type of this name that the table does not describe.
                        return Lookup::Unsettled;
                    }
                }
                _ => {}
            }
        }
        match hits.len() {
            0 => Lookup::Missing,
            1 => hits.pop().map_or(Lookup::Unsettled, Lookup::Found),
            _ => Lookup::Unsettled,
        }
    }

    /// A full name, looked up from the namespace `from` outward.
    fn rooted(&self, path: &[Segment], from: &str) -> Option<Found> {
        let mut prefix = from.to_owned();
        loop {
            let start = Segment { name: path.first()?.name.clone(), args: path.first()?.args.clone() };
            let candidate = join(&prefix, &start.name);
            let found = if self.types.contains_key(&key(&candidate, start.args.len())) {
                Some(Found::Type(key(&candidate, start.args.len())))
            } else if self.is_namespace(&candidate) {
                Some(Found::Namespace(candidate))
            } else {
                None
            };
            if let Some(mut found) = found {
                for segment in &path[1..] {
                    found = self.next(&found, segment)?;
                }
                return Some(found);
            }
            if prefix.is_empty() {
                return None;
            }
            prefix = prefix.rsplit_once('.').map_or(String::new(), |(parent, _)| parent.to_owned());
        }
    }

    fn next(&self, found: &Found, segment: &Segment) -> Option<Found> {
        let arity = segment.args.len();
        match found {
            Found::Namespace(ns) => {
                let candidate = join(ns, &segment.name);
                if self.types.contains_key(&key(&candidate, arity)) {
                    Some(Found::Type(key(&candidate, arity)))
                } else {
                    self.is_namespace(&candidate).then_some(Found::Namespace(candidate))
                }
            }
            Found::Type(owner) => self.nested(owner, &segment.name, arity, &mut Vec::new()).map(Found::Type),
        }
    }

    /// The type nested in `owner`, or in a type `owner` inherits from, named `name`.
    fn nested(&self, owner: &str, name: &str, arity: usize, seen: &mut Vec<String>) -> Option<String> {
        if seen.contains(&owner.to_owned()) {
            return None;
        }
        seen.push(owner.to_owned());
        let decl = self.types.get(owner)?;
        let candidate = key(&join(&decl.name, name), arity);
        if self.types.contains_key(&candidate) {
            return Some(candidate);
        }
        decl.bases.iter().flatten().find_map(|base| self.nested(base, name, arity, seen))
    }
}

/// Members of a declaration and what its type reaches.
impl Index {
    /// The field or property `name` of the type `owner` or of a type it inherits from, with the
    /// part that declares it. Not found when a base the project does not declare could hold it.
    pub fn variable(&self, owner: &str, name: &str) -> Option<(&Decl, &Part, &Member)> {
        self.variable_in(owner, name, &mut Vec::new())
    }

    fn variable_in(&self, owner: &str, name: &str, seen: &mut Vec<String>) -> Option<(&Decl, &Part, &Member)> {
        if seen.contains(&owner.to_owned()) {
            return None;
        }
        seen.push(owner.to_owned());
        let decl = self.types.get(owner)?;
        for part in &decl.parts {
            if let Some(member) = part.members.iter().find(|m| m.name == name && matches!(m.kind, MemberKind::Field | MemberKind::Property)) {
                return Some((decl, part, member));
            }
        }
        decl.bases.iter().flatten().find_map(|base| self.variable_in(base, name, seen).filter(|(_, _, member)| !member.mods.contains("private")))
    }

    /// The type of a member of `decl`, read where its part declares it.
    pub fn member_type(&self, key: &str, part: &Part, member: &Member) -> Option<Typed> {
        let at = Where { levels: &part.levels, outer: &part.outer, own: Some(key), type_params: &part.type_params, method_params: &member.type_params };
        let identity = self.types.get(key).map(|decl| Self::identity(decl, part, &member.type_params)).unwrap_or_default();
        self.resolve_with(member.ty.as_ref()?, &at, &identity)
    }

    /// Every type the declaration inherits from that the project declares, nearest first.
    pub fn ancestors(&self, key: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut pending = vec![key.to_owned()];
        while let Some(next) = pending.pop() {
            for base in self.types.get(&next).into_iter().flat_map(|decl| decl.bases.iter().flatten()) {
                if !found.contains(base) && base != key {
                    found.push(base.clone());
                    pending.push(base.clone());
                }
            }
        }
        found
    }

    /// What the whole project shows of the type `key` when the project declares it.
    pub fn reach(&self, key: &str) -> Option<TypeReach> {
        let decl = self.types.get(key).filter(|decl| decl.library == Library::Project)?;
        let simple = decl.name.rsplit('.').next().unwrap_or_default();
        let derived = self.bases.contains(key) || self.unresolved_bases.contains(simple);
        Some(TypeReach {
            instances: TypeInstances { derived, constructed: self.usage.may_construct(simple) },
            internals_visible: self.usage.internals_visible,
            not_serializable: self.not_serializable(key, decl),
            named_like_framework_namespace: self.framework_namespaces.iter().filter(|namespace| namespace.starts_with("System")).any(|namespace| namespace.rsplit('.').next().is_some_and(|last| last.eq_ignore_ascii_case(simple))),
        })
    }

    /// What the project says of a type written where it is used: only whether it cannot be serialized.
    pub fn use_reach(&self, key: &str) -> Option<TypeReach> {
        let decl = self.types.get(key).filter(|decl| decl.library == Library::Project)?;
        Some(TypeReach { not_serializable: self.not_serializable(key, decl), ..TypeReach::default() })
    }

    /// Whether the type is a concrete class or struct that no `Serializable` marks and whose bases are all
    /// declared in the project, so that nothing it inherits can make it serializable (the attribute is not inherited).
    fn not_serializable(&self, key: &str, decl: &Decl) -> bool {
        let plain = matches!(decl.kind, TypeKind::Class | TypeKind::Record | TypeKind::Struct) && decl.arity == 0 && !decl.mods.contains("abstract") && !decl.mods.contains("static");
        let marked = decl.parts.iter().any(|part| part.attributes.iter().any(|a| a.rsplit('.').next().is_some_and(|last| last.trim_end_matches("Attribute") == "Serializable")));
        let own = |name: &String| self.types.get(name).is_some_and(|base| base.library == Library::Project || matches!(base.name.as_str(), "System.Object" | "System.ValueType"));
        plain && !marked && !self.is_open(key) && self.ancestors(key).iter().all(own)
    }

    /// Whether the declaration or one of its ancestors has a base the project does not declare.
    pub fn is_open(&self, key: &str) -> bool {
        std::iter::once(key.to_owned()).chain(self.ancestors(key)).any(|k| self.types.get(&k).is_none_or(Decl::has_unresolved_base))
    }
}

/// The name of a tuple type, before the names of its elements: they are part of the type, so
/// that `value.Name` can be read.
const TUPLE: &str = "System.ValueTuple:";

/// The tuple of the elements and their names.
pub(super) fn tuple(elements: Vec<(String, Typed)>) -> Typed {
    let (names, types): (Vec<String>, Vec<Typed>) = elements.into_iter().unzip();
    let ty = TypeRef { name: format!("{TUPLE}{}", names.join(",")), arguments: types.into_iter().map(|typed| typed.ty).collect(), array_depth: 0, primitive: false };
    Typed { ty, decl: None }
}

/// The type of the element `name` of a tuple type: by its name or as `ItemN`.
pub(super) fn tuple_element<'t>(tuple: &'t TypeRef, name: &str) -> Option<&'t TypeRef> {
    let names = tuple.name.strip_prefix(TUPLE).filter(|_| tuple.array_depth == 0)?;
    let numbered = || name.strip_prefix("Item")?.parse::<usize>().ok()?.checked_sub(1);
    let at = names.split(',').position(|own| own == name).or_else(numbered)?;
    tuple.arguments.get(at)
}

/// A type reference of a name with no arguments.
pub(super) fn named(name: &str) -> TypeRef {
    TypeRef { name: name.to_owned(), arguments: Vec::new(), array_depth: 0, primitive: false }
}

fn push_new(hits: &mut Vec<Found>, found: Found) {
    if !hits.contains(&found) {
        hits.push(found);
    }
}
