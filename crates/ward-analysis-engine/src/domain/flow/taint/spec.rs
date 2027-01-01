//! The sources, sinks, sanitizers and propagators of one or more taint specification files.

use super::entry::{Halves, TaintEntry};
use super::overlay::Overlay;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};
use ward_analysis_api::domain::ir::{FlowSite, FlowSiteKind};

/// The name of the source entry that marks every parameter of a function.
const ANY_PARAMETER: &str = "#parameter";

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
    /// The entries that the summaries of methods give, read after the entries above.
    overlay: Option<Overlay>,
    /// The entries of each list by kind and name, built on the first lookup.
    lookup: Arc<OnceLock<[Lookup; 4]>>,
}

impl Clone for TaintSpec {
    fn clone(&self) -> Self {
        Self {
            sources: self.sources.clone(),
            sinks: self.sinks.clone(),
            sanitizers: self.sanitizers.clone(),
            propagators: self.propagators.clone(),
            overlay: self.overlay.clone(),
            lookup: Arc::default(),
        }
    }
}

fn marks_every_parameter(entry: &TaintEntry) -> bool {
    entry.kind == FlowSiteKind::Parameter && entry.name == ANY_PARAMETER
}

impl TaintSpec {
    /// Hashes every entry of the lists; the overlay is what a run derives and is left out.
    pub(super) fn hash_entries(&self, state: &mut impl std::hash::Hasher) {
        use std::hash::Hash;
        for list in [&self.sources, &self.sinks, &self.sanitizers, &self.propagators] {
            list.len().hash(state);
            list.iter().for_each(|entry| entry.hash_fields(state));
        }
    }
}

/// The specification with no entry but, with `parameters`, the source that marks every parameter
/// of a function: what the shared pass of a project runs with, the specification of no rule.
pub(super) fn baseline(parameters: bool) -> TaintSpec {
    let every = parameters.then(|| TaintEntry::new(FlowSiteKind::Parameter, ANY_PARAMETER, None, None, Vec::new()));
    TaintSpec::new(every.into_iter().collect(), Vec::new(), Vec::new(), Vec::new())
}

/// One list of entries of a specification.
#[derive(Debug, Clone, Copy)]
pub(super) enum Entries {
    Sources,
    Sinks,
    Sanitizers,
    Propagators,
}

// Building a specification.
impl TaintSpec {
    /// A specification of these entries.
    #[must_use]
    pub fn new(
        sources: Vec<TaintEntry>,
        sinks: Vec<TaintEntry>,
        sanitizers: Vec<TaintEntry>,
        propagators: Vec<TaintEntry>,
    ) -> Self {
        Self { sources, sinks, sanitizers, propagators, overlay: None, lookup: Arc::default() }
    }

    /// The specification with the derived entries of `overlay` after its own; the entries of its
    /// lists are the same, so it reads the lookup of them that this one builds.
    pub(super) fn with_overlay(&self, overlay: Overlay) -> Self {
        Self { overlay: Some(overlay), lookup: Arc::clone(&self.lookup), ..self.clone() }
    }

    /// The specification with `sources` after all its other source entries.
    pub(super) fn with_sources_after(&self, sources: impl IntoIterator<Item = TaintEntry>) -> Self {
        if let Some(mut overlay) = self.overlay.clone() {
            overlay.add_last(sources);
            return self.with_overlay(overlay);
        }
        let mut widened = self.clone();
        widened.sources.extend(sources);
        widened
    }

    /// Whether every source that marks every parameter is the one of `baseline`: it gives no
    /// assumption and both halves.
    pub(super) fn has_plain_parameter_sources(&self) -> bool {
        self.sources.iter().filter(|entry| marks_every_parameter(entry)).all(|entry| entry.assumptions.is_empty() && entry.halves == Halves::Both)
    }

    /// The specification without the sources that mark every parameter of a function, or `None` when it has none.
    /// A parameter holds what the caller passes, so a method whose return derives from its own parameters
    /// does not give back a source of its own: the argument of each call is followed instead.
    pub(super) fn without_parameter_sources(&self) -> Option<Self> {
        self.sources.iter().any(marks_every_parameter).then(|| {
            let mut own = self.clone();
            own.sources.retain(|entry| !marks_every_parameter(entry));
            own
        })
    }
}

// Splitting a specification whose sanitizers do not clean for every sink.
impl TaintSpec {
    /// The specifications to run one after the other. A sanitizer cleans a value for the whole
    /// run, also inside the methods it follows, so when some clean for markup only and some sinks
    /// run code, those sinks run apart, without them.
    #[must_use]
    pub fn passes(&self) -> Vec<Self> {
        let limited = self.sanitizers.iter().any(|entry| entry.markup_only);
        if !limited || !self.sinks.iter().any(|entry| entry.runs_code) {
            return vec![self.clone()];
        }
        let only = |runs_code: bool| self.sinks.iter().filter(|entry| entry.runs_code == runs_code).cloned().collect();
        let mut markup = self.clone();
        markup.sinks = only(false);
        markup.lookup = Arc::default();
        let mut code = self.clone();
        code.sinks = only(true);
        code.sanitizers.retain(|entry| !entry.markup_only);
        code.lookup = Arc::default();
        vec![markup, code]
    }
}

// Listing and matching its entries.
impl TaintSpec {
    #[cfg(test)]
    /// How many entries this specification holds of its own: its lists and what an overlay adds
    /// beyond the entries it shares with the project.
    pub(super) fn stored(&self) -> usize {
        let lists = [Entries::Sources, Entries::Sinks, Entries::Sanitizers, Entries::Propagators];
        lists.iter().map(|entries| self.list(*entries).len()).sum::<usize>()
            + self.overlay.as_ref().map_or(0, Overlay::own_len)
    }

    #[cfg(any(test, feature = "verify-shared"))]
    /// Every entry of every list, in order, for a comparison of two specifications.
    pub(super) fn dump(&self) -> String {
        let all = [Entries::Sources, Entries::Sinks, Entries::Sanitizers, Entries::Propagators].map(|entries| {
            let mut found: Vec<&TaintEntry> = self.list(entries).iter().collect();
            found.extend(self.overlay.iter().flat_map(|overlay| overlay.entries(entries)));
            found
        });
        format!("{all:?}")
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
        let derived = self.overlay.as_ref().map(|overlay| overlay.matching(entries, site)).into_iter().flatten();
        self.listed(entries, site).chain(derived)
    }

    fn listed<'a, 's>(&'a self, entries: Entries, site: &'s FlowSite) -> impl Iterator<Item = &'a TaintEntry> + use<'a, 's> {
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

    /// Every source entry that `matching` can give for some site, listed and derived.
    pub(super) fn all_sources(&self) -> impl Iterator<Item = &TaintEntry> {
        self.sources.iter().chain(self.overlay.iter().flat_map(Overlay::sources))
    }

    /// Whether an entry of some list matches `site`.
    pub(super) fn matches_any(&self, site: &FlowSite) -> bool {
        [Entries::Sources, Entries::Sinks, Entries::Sanitizers, Entries::Propagators]
            .into_iter()
            .any(|entries| self.first(entries, site).is_some())
    }

    /// The first entry of one list that matches `site`.
    pub(super) fn first(&self, entries: Entries, site: &FlowSite) -> Option<&TaintEntry> {
        self.matching(entries, site).next()
    }
}

/// The positions of the entries of one list that can match a site of a kind and name: those named
/// so, and those that match by something other than the name (patterns, annotations, prefixes).
#[derive(Debug, Default)]
pub(super) struct Lookup {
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
    pub(super) fn of(entries: &[TaintEntry]) -> Self {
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
    pub(super) fn candidates(&self, site: &FlowSite) -> Merged<'_> {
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
pub(super) struct Merged<'a> {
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
            name: name.into(),
            qualifier: Default::default(),
            receiver_type: None,
            annotations: vec!["Body".to_owned()].into(),
            arguments: vec![Span::NOWHERE; arguments].into(),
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
        let typed = FlowSite { receiver_type: Some("Owner20".into()), ..site(FlowSiteKind::Call, "run", 1) };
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

    #[test]
    fn a_name_that_ends_in_a_star_matches_any_member_written_but_only_a_member_read_without_arguments() {
        let wild = |kind| TaintEntry::new(kind, "*", None, Some("=process.env".to_owned()), vec![0]);
        let spec = TaintSpec::new(Vec::new(), vec![wild(FlowSiteKind::MemberWrite)], Vec::new(), vec![wild(FlowSiteKind::MemberRead)]);
        let written = FlowSite { qualifier: "process.env".into(), ..site(FlowSiteKind::MemberWrite, "HOME", 1) };
        assert!(spec.first(Entries::Sinks, &written).is_some());
        let elsewhere = FlowSite { qualifier: "other".into(), ..written.clone() };
        assert!(spec.first(Entries::Sinks, &elsewhere).is_none());
        let read_with_arguments = FlowSite { qualifier: "process.env".into(), ..site(FlowSiteKind::MemberRead, "HOME", 1) };
        assert!(spec.first(Entries::Propagators, &read_with_arguments).is_none());
        let read = FlowSite { qualifier: "process.env".into(), ..site(FlowSiteKind::MemberRead, "HOME", 0) };
        assert!(spec.first(Entries::Propagators, &read).is_some());
    }
}
