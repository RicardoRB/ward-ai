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
            Merged { left: &[], right: &[], rest: 0..list.len() }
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
    named: BTreeMap<FlowSiteKind, HashMap<String, Vec<usize>>>,
    other: BTreeMap<FlowSiteKind, Vec<usize>>,
}

impl Lookup {
    fn of(entries: &[TaintEntry]) -> Self {
        let mut lookup = Self { len: entries.len(), ..Self::default() };
        for (index, entry) in entries.iter().enumerate() {
            if entry.matches_by_name() {
                lookup.named.entry(entry.kind).or_default().entry(entry.name.clone()).or_default().push(index);
            } else {
                lookup.other.entry(entry.kind).or_default().push(index);
            }
        }
        lookup
    }

    /// The candidates for `site`, ascending.
    fn candidates(&self, site: &FlowSite) -> Merged<'_> {
        let named = self.named.get(&site.kind).and_then(|names| names.get(site.name.as_str())).map_or(&[][..], Vec::as_slice);
        let other = self.other.get(&site.kind).map_or(&[][..], Vec::as_slice);
        Merged { left: named, right: other, rest: 0..0 }
    }
}

/// Two ascending lists of positions read as one, then `rest`.
struct Merged<'a> {
    left: &'a [usize],
    right: &'a [usize],
    rest: std::ops::Range<usize>,
}

impl Iterator for Merged<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let take_left = match (self.left.first(), self.right.first()) {
            (Some(left), Some(right)) => left < right,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (None, None) => return self.rest.next(),
        };
        let side = if take_left { &mut self.left } else { &mut self.right };
        let (first, rest) = side.split_first()?;
        *side = rest;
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
}
