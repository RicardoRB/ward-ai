//! The entries that the summaries of methods give a specification, shared by the files of a project.
//!
//! The effective specification of a file is its rule's specification followed by the source, sink
//! and sanitizer entries that the summary of each method it reads gives, in the order of the
//! methods' keys. A summary the project gives does not depend on the file, so the project builds
//! the entries of all its methods once (`DerivedBase`, with its lookup) and a file reads the ones
//! of the methods it reaches (`Members`), with the entries of the methods the project does not
//! know (the layer), which it computes itself, merged in key order.

use super::entry::TaintEntry;
use super::spec::{Entries, Lookup, Merged};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use ward_analysis_api::domain::ir::FlowSite;

/// The lists that derived entries go to: sources, sinks and sanitizers, as `Entries` numbers them.
const SIDES: usize = 3;

/// The entries of one method, for each of the lists.
pub(super) type Given = [Vec<TaintEntry>; SIDES];

/// The entries of the methods of a project, in the ascending order of the keys of the methods.
#[derive(Debug, Default)]
pub(super) struct DerivedBase {
    ranks: HashMap<String, u32>,
    keys: Vec<String>,
    sides: [Side; SIDES],
}

/// The entries of one list, each with the rank of its method, and the lookup of them.
#[derive(Debug, Default)]
struct Side {
    entries: Vec<TaintEntry>,
    ranks: Vec<u32>,
    lookup: Lookup,
}

impl DerivedBase {
    /// Verify mode: the keys and the entries with the method of each, as text.
    #[cfg(any(test, feature = "verify-shared"))]
    pub(super) fn dump(&self) -> String {
        let sides: Vec<_> = self.sides.iter().map(|side| (&side.entries, &side.ranks)).collect();
        format!("{:?}{sides:?}", self.keys)
    }

    /// The entries of the methods in `given`, by key, in ascending key order; a method that gives
    /// no entry is left out.
    pub(super) fn of(given: impl IntoIterator<Item = (String, Given)>) -> Self {
        let mut base = Self::default();
        for (key, entries) in given {
            if entries.iter().all(Vec::is_empty) {
                continue;
            }
            let rank = u32::try_from(base.keys.len()).unwrap_or(u32::MAX);
            for (side, found) in base.sides.iter_mut().zip(entries) {
                side.ranks.extend(std::iter::repeat_n(rank, found.len()));
                side.entries.extend(found);
            }
            base.ranks.insert(key.clone(), rank);
            base.keys.push(key);
        }
        for side in &mut base.sides {
            side.lookup = Lookup::of(&side.entries);
        }
        base
    }

    /// The rank of the method of `key`, when it gives an entry.
    pub(super) fn rank(&self, key: &str) -> Option<u32> {
        self.ranks.get(key).copied()
    }

    /// The names that the entries of one list match; an entry of a summary matches a call by name.
    pub(super) fn names(&self, entries: Entries) -> HashSet<String> {
        self.sides.get(entries as usize).into_iter().flat_map(|side| &side.entries).map(|entry| entry.name.clone()).collect()
    }

    /// How many methods give an entry.
    pub(super) fn len(&self) -> usize {
        self.keys.len()
    }
}

/// The ranks of the methods of a base that a file reads.
#[derive(Debug, Clone, Default)]
pub(super) struct Members(Vec<u64>);

impl Members {
    /// No method of `base`.
    pub(super) fn of(base: &DerivedBase) -> Self {
        Self(vec![0; base.len().div_ceil(u64::BITS as usize)])
    }

    /// Every method of `base`.
    fn all(base: &DerivedBase) -> Self {
        let mut members = Self::of(base);
        members.0.fill(u64::MAX);
        members
    }

    pub(super) fn insert(&mut self, rank: u32) {
        if let Some(word) = self.0.get_mut((rank / u64::BITS) as usize) {
            *word |= 1 << (rank % u64::BITS);
        }
    }

    fn contains(&self, rank: u32) -> bool {
        self.0.get((rank / u64::BITS) as usize).is_some_and(|word| word >> (rank % u64::BITS) & 1 == 1)
    }
}

/// An entry of a method outside the members, with the number of keys of the base that sort before
/// the key of its method.
#[derive(Debug, Clone)]
struct Placed {
    before: u32,
    entry: TaintEntry,
}

/// Source entries added together, with the lookup of them.
#[derive(Debug)]
struct Added {
    entries: Vec<TaintEntry>,
    lookup: Lookup,
}

/// The derived entries of a file: the members of a base, the layer and the entries added last.
#[derive(Debug, Clone)]
pub(super) struct Overlay {
    base: Arc<DerivedBase>,
    members: Arc<Members>,
    layer: [Vec<Placed>; SIDES],
    last: Vec<Arc<Added>>,
}

impl Overlay {
    /// The entries of the `members` of `base`.
    pub(super) fn new(base: Arc<DerivedBase>, members: Members) -> Self {
        Self { base, members: Arc::new(members), layer: Default::default(), last: Vec::new() }
    }

    /// The entries of every method of `base`.
    pub(super) fn whole(base: impl Into<Arc<DerivedBase>>) -> Self {
        let base = base.into();
        let members = Members::all(&base);
        Self::new(base, members)
    }

    /// Adds the entries of the method of `key`, which is not a member; the methods are added in
    /// ascending key order.
    pub(super) fn add(&mut self, key: &str, given: Given) {
        let before = u32::try_from(self.base.keys.partition_point(|other| other.as_str() < key)).unwrap_or(u32::MAX);
        for (layer, found) in self.layer.iter_mut().zip(given) {
            layer.extend(found.into_iter().map(|entry| Placed { before, entry }));
        }
    }

    #[cfg(test)]
    /// How many entries the overlay holds itself, not read from a base that others read too.
    pub(super) fn own_len(&self) -> usize {
        let alone = Arc::strong_count(&self.base) == 1;
        let base = if alone { self.base.sides.iter().map(|side| side.entries.len()).sum() } else { 0 };
        base + self.layer.iter().map(Vec::len).sum::<usize>() + self.last.iter().map(|added| added.entries.len()).sum::<usize>()
    }

    /// Adds source entries after all the others.
    pub(super) fn add_last(&mut self, sources: impl IntoIterator<Item = TaintEntry>) {
        let entries: Vec<TaintEntry> = sources.into_iter().collect();
        self.last.push(Arc::new(Added { lookup: Lookup::of(&entries), entries }));
    }

    /// Every source entry: those of the members of the base, the layer and those added last.
    pub(super) fn sources(&self) -> impl Iterator<Item = &TaintEntry> {
        let at = Entries::Sources as usize;
        let base = self.base.sides.get(at).into_iter().flat_map(|side| side.entries.iter().zip(&side.ranks));
        let members = base.filter(|(_, rank)| self.members.contains(**rank)).map(|(entry, _)| entry);
        let layer = self.layer.get(at).into_iter().flatten().map(|placed| &placed.entry);
        members.chain(layer).chain(self.last.iter().flat_map(|added| &added.entries))
    }

    /// The entries of one list that match `site`, in the order of the list.
    pub(super) fn matching<'a, 's>(&'a self, entries: Entries, site: &'s FlowSite) -> Matches<'a, 's> {
        let at = entries as usize;
        let side = self.base.sides.get(at).map(|side| (side, side.lookup.candidates(site)));
        let layer = self.layer.get(at).map_or(&[][..], Vec::as_slice).iter();
        let last = if matches!(entries, Entries::Sources) { self.last.iter() } else { self.last[..0].iter() };
        Matches { site, side, members: &self.members, layer, base_next: None, layer_next: None, last, added: None }
    }

    #[cfg(any(test, feature = "verify-shared"))]
    /// The entries of one list in its order.
    pub(super) fn entries(&self, entries: Entries) -> Vec<&TaintEntry> {
        let at = entries as usize;
        let mut found = Vec::new();
        let mut layer = self.layer.get(at).map_or(&[][..], Vec::as_slice).iter().peekable();
        let side = self.base.sides.get(at);
        for (entry, rank) in side.into_iter().flat_map(|side| side.entries.iter().zip(&side.ranks)) {
            if !self.members.contains(*rank) {
                continue;
            }
            while let Some(placed) = layer.next_if(|placed| placed.before <= *rank) {
                found.push(&placed.entry);
            }
            found.push(entry);
        }
        found.extend(layer.map(|placed| &placed.entry));
        if matches!(entries, Entries::Sources) {
            found.extend(self.last.iter().flat_map(|added| &added.entries));
        }
        found
    }
}

/// The entries that match a site: the members of the base and the layer merged by key, then the
/// entries added last.
pub(super) struct Matches<'a, 's> {
    site: &'s FlowSite,
    side: Option<(&'a Side, Merged<'a>)>,
    members: &'a Members,
    layer: std::slice::Iter<'a, Placed>,
    base_next: Option<(u32, &'a TaintEntry)>,
    layer_next: Option<(u32, &'a TaintEntry)>,
    last: std::slice::Iter<'a, Arc<Added>>,
    added: Option<(&'a [TaintEntry], Merged<'a>)>,
}

impl<'a> Matches<'a, '_> {
    fn pull_base(&mut self) -> Option<(u32, &'a TaintEntry)> {
        let (site, members) = (self.site, self.members);
        let (side, candidates) = self.side.as_mut()?;
        candidates.find_map(|at| {
            let rank = side.ranks[at];
            let entry = &side.entries[at];
            (members.contains(rank) && entry.matches(site)).then_some((rank, entry))
        })
    }

    fn pull_layer(&mut self) -> Option<(u32, &'a TaintEntry)> {
        let site = self.site;
        self.layer.find(|placed| placed.entry.matches(site)).map(|placed| (placed.before, &placed.entry))
    }

    fn pull_last(&mut self) -> Option<&'a TaintEntry> {
        let site = self.site;
        loop {
            if let Some((entries, candidates)) = &mut self.added {
                let entries: &'a [TaintEntry] = entries;
                if let Some(at) = candidates.find(|at| entries[*at].matches(site)) {
                    return Some(&entries[at]);
                }
            }
            let added = self.last.next()?;
            self.added = Some((&added.entries, added.lookup.candidates(site)));
        }
    }
}

impl<'a> Iterator for Matches<'a, '_> {
    type Item = &'a TaintEntry;

    fn next(&mut self) -> Option<&'a TaintEntry> {
        if self.base_next.is_none() {
            self.base_next = self.pull_base();
        }
        if self.layer_next.is_none() {
            self.layer_next = self.pull_layer();
        }
        match (self.base_next, self.layer_next) {
            (Some((rank, entry)), Some((before, _))) if rank < before => {
                self.base_next = None;
                Some(entry)
            }
            (_, Some((_, entry))) => {
                self.layer_next = None;
                Some(entry)
            }
            (Some((_, entry)), None) => {
                self.base_next = None;
                Some(entry)
            }
            (None, None) => self.pull_last(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::{FlowSiteKind, Span};

    fn call(name: &str, owner: &str) -> TaintEntry {
        TaintEntry::new(FlowSiteKind::Call, name, Some(owner.to_owned()), Some(owner.to_owned()), Vec::new())
    }

    fn site(name: &str, owner: &str) -> FlowSite {
        FlowSite {
            kind: FlowSiteKind::Call,
            name: name.into(),
            qualifier: owner.into(),
            receiver_type: Some(owner.into()),
            annotations: Default::default(),
            arguments: vec![Span::NOWHERE].into(),
            span: Span::NOWHERE,
        }
    }

    fn base() -> Arc<DerivedBase> {
        let sinks = |owner: &str| [Vec::new(), vec![call("run", owner)], Vec::new()];
        Arc::new(DerivedBase::of(["B#run/1", "D#run/1", "F#run/1", "H#none/0"].map(|key| (key.to_owned(), sinks(&key[..1])))))
    }

    fn owners<'a>(found: impl Iterator<Item = &'a TaintEntry>) -> String {
        found.filter_map(|entry| entry.receiver.as_deref()).collect()
    }

    #[test]
    fn the_members_of_the_base_and_the_layer_read_in_key_order() {
        let base = base();
        let mut members = Members::of(&base);
        for key in ["B#run/1", "F#run/1"] {
            members.insert(base.rank(key).unwrap());
        }
        let mut overlay = Overlay::new(base, members);
        overlay.add("C#run/1", [Vec::new(), vec![call("run", "C")], Vec::new()]);
        overlay.add("G#run/1", [Vec::new(), vec![call("run", "G")], Vec::new()]);
        overlay.add("run/1", [Vec::new(), vec![call("run", "x")], Vec::new()]);
        let every = FlowSite { receiver_type: None, qualifier: "none".into(), ..site("run", "") };
        assert_eq!(owners(overlay.entries(Entries::Sinks).into_iter()), "BCFGx");
        assert_eq!(owners(overlay.matching(Entries::Sinks, &site("run", "C"))), "C");
        assert_eq!(owners(overlay.matching(Entries::Sinks, &site("run", "D"))), "", "D is not a member");
        assert_eq!(overlay.matching(Entries::Sinks, &every).count(), 0);
        assert_eq!(overlay.matching(Entries::Sources, &site("run", "B")).count(), 0);
    }

    #[test]
    fn the_entries_added_last_come_after_the_derived_ones() {
        let base = base();
        let mut overlay = Overlay::new(base, Members::default());
        overlay.add("A#run/1", [vec![call("run", "A")], Vec::new(), Vec::new()]);
        overlay.add_last([call("run", "Z")]);
        assert_eq!(owners(overlay.entries(Entries::Sources).into_iter()), "AZ");
        assert_eq!(owners(overlay.matching(Entries::Sources, &site("run", "Z"))), "Z");
        assert_eq!(overlay.entries(Entries::Sinks).len(), 0);
        overlay.add_last([call("other", "Y"), call("run", "Z")]);
        assert_eq!(owners(overlay.entries(Entries::Sources).into_iter()), "AZYZ");
        assert_eq!(owners(overlay.matching(Entries::Sources, &site("run", "Z"))), "ZZ", "each group is read");
        assert_eq!(overlay.matching(Entries::Sinks, &site("run", "Z")).count(), 0);
    }

    #[test]
    fn the_whole_of_a_base_reads_every_method() {
        let sinks = |owner: &str| [Vec::new(), vec![call("run", owner)], Vec::new()];
        let overlay = Overlay::whole(DerivedBase::of(["B", "D"].map(|owner| (owner.to_owned(), sinks(owner)))));
        assert_eq!(owners(overlay.entries(Entries::Sinks).into_iter()), "BD");
        assert_eq!(owners(overlay.matching(Entries::Sinks, &site("run", "D"))), "D");
    }

    /// A small deterministic generator (xorshift), so a failing seed repeats.
    struct Seeded(u64);

    impl Seeded {
        fn below(&mut self, bound: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % bound
        }
    }

    /// The identity of an entry: the key number and the position it was given at.
    fn id(entry: &TaintEntry) -> Vec<usize> {
        entry.arguments.clone()
    }

    #[test]
    fn the_overlay_reads_what_the_flat_list_of_the_same_entries_reads() {
        for seed in 1..=200_u64 {
            let mut random = Seeded(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            // keys in ascending order; each gives 0-2 sink entries over three names and two owners
            let keys: Vec<String> = (0..24).map(|number| format!("K{number:02}")).collect();
            let given = |random: &mut Seeded, number: usize| -> Vec<TaintEntry> {
                (0..random.below(3) as usize)
                    .map(|at| {
                        let owner = ["A", "B"][random.below(2) as usize];
                        let name = ["x", "y", "z"][random.below(3) as usize];
                        let mut entry = call(name, owner);
                        entry.arguments = vec![number, at];
                        entry
                    })
                    .collect()
            };
            let all: Vec<Vec<TaintEntry>> = (0..keys.len()).map(|number| given(&mut random, number)).collect();
            // a key is in the base, or only in the layer (not known by the project)
            let in_base: Vec<bool> = keys.iter().map(|_| random.below(4) != 0).collect();
            let base = Arc::new(DerivedBase::of(keys.iter().zip(&all).zip(&in_base).filter(|(_, base)| **base).map(
                |((key, entries), _)| (key.clone(), [Vec::new(), entries.clone(), Vec::new()]),
            )));
            let mut members = Members::of(&base);
            let mut chosen = vec![false; keys.len()];
            for (number, key) in keys.iter().enumerate() {
                let member = random.below(2) == 0;
                match base.rank(key) {
                    Some(rank) if member => {
                        members.insert(rank);
                        chosen[number] = true;
                    }
                    Some(_) => {}
                    None => chosen[number] = member,
                }
            }
            let mut overlay = Overlay::new(base.clone(), members);
            for (number, key) in keys.iter().enumerate() {
                if chosen[number] && base.rank(key).is_none() {
                    overlay.add(key, [Vec::new(), all[number].clone(), Vec::new()]);
                }
            }
            let flat: Vec<&TaintEntry> = (0..keys.len()).filter(|number| chosen[*number]).flat_map(|number| &all[number]).collect();
            let found: Vec<Vec<usize>> = overlay.entries(Entries::Sinks).into_iter().map(id).collect();
            assert_eq!(found, flat.iter().map(|entry| id(entry)).collect::<Vec<_>>(), "seed {seed}");
            for (name, owner) in [("x", "A"), ("y", "B"), ("z", "A"), ("x", "C")] {
                let site = site(name, owner);
                let expected: Vec<Vec<usize>> = flat.iter().filter(|entry| entry.matches(&site)).map(|entry| id(entry)).collect();
                let read: Vec<Vec<usize>> = overlay.matching(Entries::Sinks, &site).map(id).collect();
                assert_eq!(read, expected, "seed {seed} site {name} {owner}");
                assert_eq!(overlay.matching(Entries::Sinks, &site).next().map(id), expected.first().cloned(), "first, seed {seed}");
            }
        }
    }
}
