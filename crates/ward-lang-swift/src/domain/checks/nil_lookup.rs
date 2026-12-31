//! Which declaration a name of `swift-redundant-nil-coalescing` reads, nearest scope first as
//! Swift resolves it, and what that declaration says.
use super::nil_coalescing::Name;
use super::nil_declarations::{Binding, Declarations, Optionality, Read};
use super::nil_collections::{Member, element, member as member_of};
use std::collections::BTreeMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The types whose members an array or a set has.
const COLLECTIONS: [&str; 8] = [
    "Array",
    "Set",
    "Sequence",
    "Collection",
    "MutableCollection",
    "BidirectionalCollection",
    "RandomAccessCollection",
    "RangeReplaceableCollection",
];

/// The declarations of a name at the nearest level that has one.
struct Found<'d, 'a> {
    values: Vec<&'d Binding<'a>>,
    functions: Vec<&'d Binding<'a>>,
}

impl<'a> Declarations<'a> {
    /// What the value `name` is at `read`.
    pub(super) fn value(&self, name: Name<'_>, read: Read) -> Optionality {
        self.agreed(name, read, |type_| self.types.depth(type_))
    }

    /// What a subscript of the value `name` is.
    pub(super) fn element(&self, name: Name<'_>, read: Read) -> Optionality {
        self.agreed(name, read, |type_| element(&self.types, type_))
    }

    /// What `member` of the value `name` is. Unknown when the file gives the collection types a
    /// member of that name itself.
    pub(super) fn member(&self, name: Name<'_>, member: Member, read: Read) -> Optionality {
        if extends_collections(self, member.name()) {
            return Optionality::Unknown;
        }
        self.agreed(name, read, |type_| member_of(&self.types, type_, member))
    }

    /// The written types the value `name` can have at `read`: one for each declaration of the
    /// nearest level, none for a declaration without a written type.
    pub(super) fn written_types(&self, name: Name<'_>, read: Read) -> Vec<Option<&'a SyntaxNode>> {
        self.nearest(name, read).map(|found| found.values.iter().map(|binding| binding.type_).collect()).unwrap_or_default()
    }

    /// The written result types of the functions that a call of `name` can mean at `read`.
    pub(super) fn written_results(&self, name: Name<'_>, read: Read) -> Vec<Option<&'a SyntaxNode>> {
        let Some(found) = self.nearest(name, read).filter(|found| found.values.is_empty() && !self.types.declares(name.text)) else {
            return Vec::new();
        };
        found.functions.iter().map(|binding| binding.type_).collect()
    }

    /// The answer every value of the nearest level gives. Unknown when they differ, when one has no
    /// written type, or when the level only has a function of the name.
    fn agreed(&self, name: Name<'_>, read: Read, answer: impl Fn(&SyntaxNode) -> Optionality) -> Optionality {
        let Some(found) = self.nearest(name, read) else { return Optionality::Unknown };
        let mut answers = found.values.iter().map(|binding| binding.type_.map_or(Optionality::Unknown, &answer));
        let first = answers.next().unwrap_or(Optionality::Unknown);
        if answers.all(|other| other == first) { first } else { Optionality::Unknown }
    }

    /// What a call of `name` returns: known only when the nearest level that has the name holds one
    /// function of it and no value, and no type of the file takes the name.
    pub(super) fn result(&self, name: Name<'_>, read: Read) -> Optionality {
        if self.types.declares(name.text) {
            return Optionality::Unknown;
        }
        let Some(found) = self.nearest(name, read) else { return Optionality::Unknown };
        match (found.values.as_slice(), found.functions.as_slice()) {
            ([], [function]) => function.type_.map_or(Optionality::Unknown, |type_| self.types.depth(type_)),
            _ => Optionality::Unknown,
        }
    }

    /// The declarations of the nearest level that has the name, walking outward from the read;
    /// `self.name` reads the nearest type only. None when nothing has it, or when a declaration the
    /// file does not show, or a later local, may be the one read.
    fn nearest(&self, name: Name<'_>, read: Read) -> Option<Found<'_, 'a>> {
        let mut unseen = false;
        let mut in_function = false;
        for scope in std::iter::successors(Some(read.scope), |&inner| self.scopes[inner].parent) {
            let level = &self.scopes[scope];
            if name.on_self && level.type_.is_none() {
                continue;
            }
            let found = self.at_level(name.text, scope, read);
            if !found.values.is_empty() || !found.functions.is_empty() {
                return (!unseen).then_some(found);
            }
            // a local function may run after a later local of the block around it is declared
            if name.on_self || in_function && self.declared_later(name.text, scope, read) {
                return None;
            }
            unseen |= level.type_.as_ref().is_some_and(|type_| self.open_types.contains(&type_.path));
            in_function |= level.function;
        }
        None
    }

    /// What the level of `scope` has of the name and `read` can see.
    fn at_level(&self, name: &str, scope: usize, read: Read) -> Found<'_, 'a> {
        let mut values = of_level(self, &self.values, name, scope);
        values.retain(|binding| binding.reach.is_none_or(|reach| reach.from <= read.offset && read.offset <= reach.to));
        Found { values, functions: of_level(self, &self.functions, name, scope) }
    }

    /// Whether a local of that block, declared after the read, takes the name.
    fn declared_later(&self, name: &str, scope: usize, read: Read) -> bool {
        let values = of_level(self, &self.values, name, scope);
        values.iter().any(|binding| binding.reach.is_some_and(|reach| reach.to == usize::MAX && read.offset < reach.from))
    }
}

/// Whether the file gives a collection type a member of that name.
fn extends_collections(declarations: &Declarations<'_>, member: &str) -> bool {
    let declared = [&declarations.values, &declarations.functions].into_iter().filter_map(|names| names.get(member));
    declared.flatten().any(|binding| {
        let owner = declarations.scopes[binding.scope].type_.as_ref().map(|type_| type_.name.as_str());
        owner.is_some_and(|owner| COLLECTIONS.contains(&owner.trim_start_matches("Swift.")))
    })
}

/// The declarations of the name in `scope`, and in every other scope of its type.
fn of_level<'d, 'a>(declarations: &Declarations<'a>, names: &'d BTreeMap<String, Vec<Binding<'a>>>, name: &str, scope: usize) -> Vec<&'d Binding<'a>> {
    let type_path = |of: usize| declarations.scopes[of].type_.as_ref().map(|type_| type_.path.as_str());
    let path = type_path(scope);
    let same_level = |binding: &&Binding<'a>| {
        binding.scope == scope || path.is_some() && type_path(binding.scope) == path
    };
    names.get(name).into_iter().flatten().filter(same_level).collect()
}
