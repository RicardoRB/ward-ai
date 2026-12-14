//! The project table and the lookup of a written type name in the scope of a declaration, by the
//! rules of C#: enclosing types and what they inherit, then each enclosing namespace with its
//! usings, innermost first. A name that is not a type the project declares is not resolved.

use super::expr::{Head, Segment, TypeExpr};
use super::model::{Decl, Level, Member, MemberKind, Part, Using, join, key};
use super::read::Declared;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::types::TypeRef;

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

#[derive(Debug, Clone, PartialEq, Eq)]
enum Found {
    Type(String),
    Namespace(String),
}

/// The types of the project.
#[derive(Debug, Default)]
pub(super) struct Index {
    types: BTreeMap<String, Decl>,
    namespaces: BTreeSet<String>,
    global_usings: Vec<Using>,
    sites: BTreeMap<(String, usize), (String, usize)>,
}

impl Index {
    pub fn build(declared: Declared) -> Self {
        let mut index = Self { types: declared.types, namespaces: declared.namespaces, global_usings: declared.global_usings, sites: declared.sites };
        // Twice: a base can be a nested type that another base declares.
        for _ in 0..2 {
            let resolved: Vec<(String, Vec<Option<String>>)> = index.types.iter().map(|(name, decl)| (name.clone(), index.bases_of(decl))).collect();
            for (name, bases) in resolved {
                if let Some(decl) = index.types.get_mut(&name) {
                    decl.bases = bases;
                }
            }
        }
        index
    }

    fn bases_of(&self, decl: &Decl) -> Vec<Option<String>> {
        let mut bases: Vec<Option<String>> = Vec::new();
        for part in &decl.parts {
            let at = Where { levels: &part.levels, outer: &part.outer, own: None, type_params: &part.type_params, method_params: &[] };
            for base in &part.bases {
                let found = base.as_ref().and_then(|written| self.resolve(written, &at)).and_then(|typed| typed.decl);
                if found.is_none() || !bases.contains(&found) {
                    bases.push(found);
                }
            }
        }
        bases
    }

    /// A digest of everything another file can read: the declarations and the global usings.
    pub fn digest(&self) -> String {
        format!("{:?}|{:?}|{:?}", self.types, self.namespaces, self.global_usings)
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

    pub fn has_file(&self, file: &str) -> bool {
        self.sites.range((file.to_owned(), 0)..).next().is_some_and(|((path, _), _)| path == file)
    }

    /// The type of `this` in the declaration `key`: none for a generic one.
    pub fn plain(&self, key: &str) -> Option<Typed> {
        let decl = self.types.get(key)?;
        (decl.arity == 0).then(|| Typed { ty: named(&decl.name), decl: Some(key.to_owned()) })
    }

    /// The type a written type names in `at`, or none when it is not known.
    pub fn resolve(&self, written: &TypeExpr, at: &Where<'_>) -> Option<Typed> {
        let base = match &written.head {
            Head::Keyword(name, primitive) => Typed { ty: TypeRef { name: (*name).to_owned(), arguments: Vec::new(), array_depth: 0, primitive: *primitive }, decl: None },
            Head::Path(segments) => self.path(segments, at)?,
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

    fn path(&self, segments: &[Segment], at: &Where<'_>) -> Option<Typed> {
        let first = segments.first()?;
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
        let arguments = last.args.iter().map(|arg| self.resolve(arg, at).map(|typed| typed.ty)).collect::<Option<Vec<_>>>()?;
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
            } else if more && self.namespaces.contains(&candidate) {
                Some(Found::Namespace(candidate))
            } else {
                None
            };
            let global = if depth == 0 { self.global_usings.as_slice() } else { &[] };
            let found = match found {
                Some(found) => Some(found),
                None => match self.through_usings(level.usings.iter().chain(global), segment, more, &level.namespace)? {
                    Some(found) => Some(found),
                    None => {
                        external_inside |= level.usings.iter().chain(global).any(|using| matches!(using, Using::Namespace(ns) if !self.namespaces.contains(ns)));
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

    /// The name through the aliases and the namespaces of `usings`: `Some(None)` when none gives
    /// it, and `None` when an alias gives a type the project does not declare.
    fn through_usings<'u>(&self, usings: impl Iterator<Item = &'u Using>, segment: &Segment, more: bool, namespace: &str) -> Option<Option<Found>> {
        let arity = segment.args.len();
        let mut hits = Vec::new();
        for using in usings {
            match using {
                Using::Alias(name, target) if *name == segment.name => {
                    let target = target.as_ref()?;
                    let Head::Path(path) = &target.head else { return None };
                    return self.rooted(path, namespace).map(Some);
                }
                Using::Namespace(ns) if self.namespaces.contains(ns) => {
                    let candidate = key(&join(ns, &segment.name), arity);
                    if self.types.contains_key(&candidate) {
                        push_new(&mut hits, Found::Type(candidate));
                    } else if more && self.namespaces.contains(&join(ns, &segment.name)) {
                        push_new(&mut hits, Found::Namespace(join(ns, &segment.name)));
                    }
                }
                _ => {}
            }
        }
        match hits.len() {
            0 => Some(None),
            1 => Some(hits.pop()),
            _ => None,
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
            } else if self.namespaces.contains(&candidate) {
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
                    self.namespaces.contains(&candidate).then_some(Found::Namespace(candidate))
                }
            }
            Found::Type(owner) => self.nested(owner, &segment.name, arity, &mut Vec::new()).map(Found::Type),
        }
    }

    /// The type nested in `owner`, or in a type `owner` inherits from, named `name`.
    fn nested(&self, owner: &str, name: &str, arity: usize, seen: &mut Vec<String>) -> Option<String> {
        if seen.iter().any(|done| done == owner) {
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

    /// The field or property `name` of the type `owner` or of a type it inherits from, with the
    /// part that declares it. Not found when a base the project does not declare could hold it.
    pub fn variable(&self, owner: &str, name: &str) -> Option<(&Decl, &Part, &Member)> {
        self.variable_in(owner, name, &mut Vec::new())
    }

    fn variable_in(&self, owner: &str, name: &str, seen: &mut Vec<String>) -> Option<(&Decl, &Part, &Member)> {
        if seen.iter().any(|done| done == owner) {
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
        self.resolve(member.ty.as_ref()?, &at)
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

    /// Whether the declaration or one of its ancestors has a base the project does not declare.
    pub fn is_open(&self, key: &str) -> bool {
        std::iter::once(key.to_owned()).chain(self.ancestors(key)).any(|k| self.types.get(&k).is_none_or(Decl::has_unresolved_base))
    }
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
