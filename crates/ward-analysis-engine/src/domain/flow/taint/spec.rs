//! The sources, sinks, sanitizers and propagators of one or more taint specification files.

use super::entry::TaintEntry;
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind};

/// The entries of a taint specification.
#[derive(Debug, Default)]
pub struct TaintSpec {
    /// The entries that introduce untrusted values.
    pub sources: Vec<TaintEntry>,
    /// The entries that must not receive untrusted values in their guarded arguments.
    pub sinks: Vec<TaintEntry>,
    /// The entries whose results are clean.
    pub sanitizers: Vec<TaintEntry>,
    /// The entries that carry taint to their results.
    pub propagators: Vec<TaintEntry>,
    /// The entries of each list by kind and name, built on the first lookup.
    lookup: OnceLock<[Lookup; 4]>,
}

impl Clone for TaintSpec {
    fn clone(&self) -> Self {
        Self {
            sources: self.sources.clone(),
            sinks: self.sinks.clone(),
            sanitizers: self.sanitizers.clone(),
            propagators: self.propagators.clone(),
            lookup: OnceLock::new(),
        }
    }
}

/// One list of entries of a specification.
#[derive(Debug, Clone, Copy)]
pub(super) enum Entries {
    Sources,
    Sinks,
    Sanitizers,
    Propagators,
}

impl TaintSpec {
    /// A specification of these entries.
    #[must_use]
    pub fn new(
        sources: Vec<TaintEntry>,
        sinks: Vec<TaintEntry>,
        sanitizers: Vec<TaintEntry>,
        propagators: Vec<TaintEntry>,
    ) -> Self {
        Self { sources, sinks, sanitizers, propagators, lookup: OnceLock::new() }
    }

    /// Joins specifications, keeping the entries of each in file order.
    #[must_use]
    pub fn combine(specs: &[Self]) -> Self {
        let mut all = Self::default();
        for spec in specs {
            all.sources.extend(spec.sources.iter().cloned());
            all.sinks.extend(spec.sinks.iter().cloned());
            all.sanitizers.extend(spec.sanitizers.iter().cloned());
            all.propagators.extend(spec.propagators.iter().cloned());
        }
        all
    }

    fn list(&self, entries: Entries) -> &[TaintEntry] {
        match entries {
            Entries::Sources => &self.sources,
            Entries::Sinks => &self.sinks,
            Entries::Sanitizers => &self.sanitizers,
            Entries::Propagators => &self.propagators,
        }
    }

    /// The entries of one list that match `site`, in list order.
    pub(super) fn matching<'a, 's>(&'a self, entries: Entries, site: &'s FlowSite) -> impl Iterator<Item = &'a TaintEntry> + use<'a, 's> {
        let list = self.list(entries);
        let lookup = &self.lookup.get_or_init(|| {
            [Entries::Sources, Entries::Sinks, Entries::Sanitizers, Entries::Propagators].map(|e| Lookup::of(self.list(e)))
        })[entries as usize];
        // A list that grew after the lookup was built is read whole.
        let candidates = if lookup.len == list.len() {
            lookup.candidates(site)
        } else {
            Merged { lists: [&[], &[], &[]], rest: 0..list.len() }
        };
        candidates.map(move |index| &list[index]).filter(move |entry| entry.matches(site))
    }

    /// The first entry of one list that matches `site`.
    pub(super) fn first(&self, entries: Entries, site: &FlowSite) -> Option<&TaintEntry> {
        self.matching(entries, site).next()
    }
}

/// The positions of the entries of one list that can match a site of a kind and name: those named
/// so, and those that match by something other than the name (patterns, annotations, prefixes).
#[derive(Debug, Default)]
struct Lookup {
    len: usize,
    named: BTreeMap<FlowSiteKind, HashMap<String, Named>>,
    other: BTreeMap<FlowSiteKind, Vec<usize>>,
}

/// The positions of the entries of one kind and name, by the receiver type they require: a site
/// whose receiver type is known matches only entries of that receiver or with none, so the many
/// entries that several methods of one name give (one per owner) are not all read for it.
#[derive(Debug, Default)]
struct Named {
    bare: Vec<usize>,
    by_receiver: HashMap<String, Vec<usize>>,
    receivered: Vec<usize>,
}

impl Lookup {
    fn of(entries: &[TaintEntry]) -> Self {
        let mut lookup = Self { len: entries.len(), ..Self::default() };
        for (index, entry) in entries.iter().enumerate() {
            if !entry.matches_by_name() {
                lookup.other.entry(entry.kind).or_default().push(index);
                continue;
            }
            let named = lookup.named.entry(entry.kind).or_default().entry(entry.name.clone()).or_default();
            match &entry.receiver {
                Some(receiver) => {
                    named.by_receiver.entry(receiver.clone()).or_default().push(index);
                    named.receivered.push(index);
                }
                None => named.bare.push(index),
            }
        }
        lookup
    }

    /// The candidates for `site`, ascending.
    fn candidates(&self, site: &FlowSite) -> Merged<'_> {
        let other = self.other.get(&site.kind).map_or(&[][..], Vec::as_slice);
        let Some(named) = self.named.get(&site.kind).and_then(|names| names.get(site.name.as_str())) else {
            return Merged { lists: [other, &[], &[]], rest: 0..0 };
        };
        let by_receiver = match &site.receiver_type {
            Some(found) => named.by_receiver.get(found.as_str()).map_or(&[][..], Vec::as_slice),
            None => named.receivered.as_slice(),
        };
        Merged { lists: [by_receiver, named.bare.as_slice(), other], rest: 0..0 }
    }
}

/// Ascending lists of positions read as one, then `rest`.
struct Merged<'a> {
    lists: [&'a [usize]; 3],
    rest: std::ops::Range<usize>,
}

impl Iterator for Merged<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let side = self
            .lists
            .iter()
            .enumerate()
            .filter_map(|(at, list)| list.first().map(|first| (*first, at)))
            .min()
            .map(|(_, at)| at);
        let Some(at) = side else {
            return self.rest.next();
        };
        let (first, rest) = self.lists[at].split_first()?;
        self.lists[at] = rest;
        Some(*first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::Span;

    fn site(kind: FlowSiteKind, name: &str, arguments: usize) -> FlowSite {
        FlowSite {
            kind,
            name: name.to_owned(),
            qualifier: String::new(),
            receiver_type: None,
            annotations: vec!["Body".to_owned()],
            arguments: vec![Span::NOWHERE; arguments],
            span: Span::NOWHERE,
        }
    }

    fn entry(kind: FlowSiteKind, name: &str) -> TaintEntry {
        TaintEntry::new(kind, name, None, None, Vec::new())
    }

    #[test]
    fn the_lookup_gives_the_matching_entries_in_list_order() {
        let sources = vec![
            entry(FlowSiteKind::Call, "read"),
            entry(FlowSiteKind::MemberRead, "head*"),
            entry(FlowSiteKind::Parameter, "Body"),
            entry(FlowSiteKind::MemberRead, "header"),
            entry(FlowSiteKind::Call, "read"),
        ];
        let spec = TaintSpec::new(sources, Vec::new(), Vec::new(), Vec::new());
        let header = site(FlowSiteKind::MemberRead, "header", 0);
        let found: Vec<&str> = spec.matching(Entries::Sources, &header).map(|e| e.name.as_str()).collect();
        assert_eq!(found, ["head*", "header"]);
        let read = site(FlowSiteKind::Call, "read", 1);
        assert_eq!(spec.matching(Entries::Sources, &read).count(), 2);
        assert_eq!(spec.first(Entries::Sources, &site(FlowSiteKind::Parameter, "x", 0)).map(|e| e.name.as_str()), Some("Body"));
        assert!(spec.first(Entries::Sinks, &read).is_none());
    }

    #[test]
    fn an_entry_added_after_a_lookup_is_still_found() {
        let mut spec = TaintSpec::default();
        let read = site(FlowSiteKind::Call, "read", 1);
        assert!(spec.first(Entries::Sources, &read).is_none());
        spec.sources.push(entry(FlowSiteKind::Call, "read"));
        assert!(spec.first(Entries::Sources, &read).is_some());
        assert!(spec.clone().first(Entries::Sources, &read).is_some());
    }

    #[test]
    fn entries_of_other_receivers_are_not_read_for_a_site_of_a_known_receiver() {
        let owned = |owner: &str| TaintEntry::new(FlowSiteKind::Call, "run", Some(owner.to_owned()), Some(owner.to_owned()), Vec::new());
        let mut sinks: Vec<TaintEntry> = (0..50).map(|at| owned(&format!("Owner{at}"))).collect();
        sinks.insert(7, entry(FlowSiteKind::Call, "run"));
        let spec = TaintSpec::new(Vec::new(), sinks, Vec::new(), Vec::new());
        let typed = FlowSite { receiver_type: Some("Owner20".to_owned()), ..site(FlowSiteKind::Call, "run", 1) };
        let read = |site: &FlowSite| {
            let lookup = spec.lookup.get_or_init(|| [Entries::Sources, Entries::Sinks, Entries::Sanitizers, Entries::Propagators].map(|e| Lookup::of(spec.list(e))));
            lookup[Entries::Sinks as usize].candidates(site).count()
        };
        assert_eq!(read(&typed), 2, "the entry without a receiver and the one of Owner20");
        let found: Vec<Option<&str>> = spec.matching(Entries::Sinks, &typed).map(|e| e.receiver.as_deref()).collect();
        assert_eq!(found, [None, Some("Owner20")], "in list order");
        let untyped = site(FlowSiteKind::Call, "run", 1);
        assert_eq!(read(&untyped), 51, "a site of no known receiver reads every entry of the name");
        assert_eq!(spec.matching(Entries::Sinks, &untyped).count(), 1, "only the entry without a receiver matches");
    }
}
