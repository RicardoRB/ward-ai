//! What the Swift summaries say the public declarations expose, and which of the declarations that
//! only their module spells must stay public because of it. The facts are the entries with a
//! prefix among the used names (`summary/interface.rs` of the Swift crate writes them).
use super::accessibility::last_component;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{FileSummary, Symbol};

/// A public declaration that only its module spells: its file, its module and itself.
pub(super) type Candidate<'a> = (&'a str, String, &'a Symbol);

/// The requirements of the common protocols of the standard library, as its sources declare them;
/// those with none could make no member a witness. Any other protocol or class from outside the
/// project may require every member.
const STANDARD: [(&str, &[&str]); 14] = [
    ("Any", &[]),
    ("AnyObject", &[]),
    ("Codable", &["encode", "init"]),
    ("Comparable", &["==", "<", "<=", ">", ">="]),
    ("Copyable", &[]),
    ("CustomDebugStringConvertible", &["debugDescription"]),
    ("CustomStringConvertible", &["description"]),
    ("Decodable", &["init"]),
    ("Encodable", &["encode"]),
    ("Equatable", &["=="]),
    ("Error", &[]),
    ("Hashable", &["==", "hash", "hashValue"]),
    ("Identifiable", &["ID", "id"]),
    ("Sendable", &[]),
];

fn standard_requirements(name: &str) -> Option<&'static [&'static str]> {
    STANDARD.iter().find(|(protocol, _)| *protocol == name).map(|(_, requirements)| *requirements)
}

/// A name that a signature or an inlinable body writes, and the declarations it is written in.
struct Exposed<'a> {
    kind: &'a str,
    /// The places of those declarations: all of them must stay public for the name to be exposed.
    chain: Vec<(&'a str, &'a str)>,
    name: &'a str,
}

#[derive(Default)]
pub(super) struct Interface<'a> {
    exposed: Vec<Exposed<'a>>,
    pinned: BTreeSet<(&'a str, &'a str)>,
    overrides: BTreeSet<(&'a str, &'a str)>,
    owners: BTreeMap<(&'a str, &'a str), &'a str>,
    conforms: BTreeMap<&'a str, BTreeSet<&'a str>>,
    requirements: BTreeSet<(&'a str, &'a str)>,
    members: BTreeMap<&'a str, BTreeSet<&'a str>>,
    classes: BTreeSet<&'a str>,
    types: BTreeSet<&'a str>,
    libraries: BTreeSet<&'a str>,
}

fn place(symbol: &Symbol) -> String {
    format!("{}.{}", symbol.span.start_line(), symbol.span.start_column())
}

impl<'a> Interface<'a> {
    pub(super) fn of(summaries: &[&'a FileSummary]) -> Self {
        let mut found = Self::default();
        for summary in summaries {
            summary.used_names.iter().for_each(|entry| found.read(&summary.path, entry));
            let types = summary.declared.iter().filter(|symbol| symbol.kind.is_empty() || symbol.kind == "protocol");
            let public = summary.exports.iter().filter(|symbol| symbol.kind == "public:type");
            found.types.extend(types.chain(public).map(|symbol| last_component(&symbol.name)));
        }
        found
    }

    fn read(&mut self, path: &'a str, entry: &'a str) {
        let Some((kind, rest)) = entry.split_once(':') else {
            return;
        };
        let pair = rest.split_once(':');
        match (kind, pair) {
            ("api", Some((kind, rest))) => {
                if let Some((chain, name)) = rest.split_once(':') {
                    let chain = chain.split(',').filter(|place| !place.is_empty()).map(|place| (path, place)).collect();
                    self.exposed.push(Exposed { kind, chain, name });
                }
            }
            ("owner", Some((place, owner))) => {
                self.owners.insert((path, place), owner);
            }
            ("conforms", Some((owner, name))) => {
                self.conforms.entry(owner).or_default().insert(name);
            }
            ("requires", Some(requirement)) => {
                self.requirements.insert(requirement);
            }
            ("member", Some((owner, name))) => {
                self.members.entry(owner).or_default().insert(name);
            }
            ("pinned", None) => {
                self.pinned.insert((path, rest));
            }
            ("override", None) => {
                self.overrides.insert((path, rest));
            }
            ("class", None) => {
                self.classes.insert(rest);
            }
            ("library", None) => {
                self.libraries.insert(rest);
            }
            _ => {}
        }
    }

    /// Whether the file at `path` is part of a library product.
    pub(super) fn published(&self, path: &str) -> bool {
        let below = |directory: &&str| path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'));
        self.libraries.contains("*") || self.libraries.iter().any(below)
    }

    /// Whether something that spells no Swift name calls `symbol`.
    pub(super) fn pinned(&self, path: &str, symbol: &Symbol) -> bool {
        self.pinned.contains(&(path, place(symbol).as_str()))
    }

    /// Those of `candidates` that nothing keeps public: each that stays public may keep others,
    /// until no more do.
    pub(super) fn internal(&self, mut candidates: Vec<Candidate<'a>>, outside: &dyn Fn(&str, &str) -> bool) -> Vec<Candidate<'a>> {
        loop {
            let pending: BTreeSet<(&str, String)> = candidates.iter().map(|(path, _, symbol)| (*path, place(symbol))).collect();
            let names: BTreeSet<&str> = candidates.iter().map(|(_, _, symbol)| last_component(&symbol.name)).collect();
            let live: Vec<&Exposed> = self
                .exposed
                .iter()
                .filter(|fact| fact.chain.iter().all(|(path, place)| !pending.contains(&(*path, (*place).to_owned()))))
                .collect();
            let written: BTreeSet<&str> = live.iter().filter(|fact| fact.kind == "type").map(|fact| fact.name).collect();
            let values: BTreeSet<&str> = live.iter().filter(|fact| fact.kind == "value").map(|fact| fact.name).collect();
            let supers: BTreeSet<&str> =
                live.iter().filter(|fact| fact.kind == "super" && self.classes.contains(fact.name)).map(|fact| fact.name).collect();
            let before = candidates.len();
            candidates.retain(|(path, _, symbol)| {
                let name = last_component(&symbol.name);
                let is_type = symbol.kind == "public:type";
                !(values.contains(name)
                    || is_type && (written.contains(name) || supers.contains(name) || self.used_through(path, name, outside))
                    || self.required_by_a_type(path, symbol, &names))
            });
            if candidates.len() == before {
                return candidates;
            }
        }
    }

    /// Whether another module uses a public member of an extension of the protocol `name`.
    fn used_through(&self, path: &str, name: &str, outside: &dyn Fn(&str, &str) -> bool) -> bool {
        self.members.get(name).into_iter().flatten().any(|member| outside(path, member))
            && self.requirements.iter().any(|(protocol, _)| *protocol == name)
    }

    /// Whether the member `symbol` may be a witness or an override, which must be as visible as
    /// its type; `pending` holds the names of the declarations that may still become internal.
    fn required_by_a_type(&self, path: &str, symbol: &Symbol, pending: &BTreeSet<&str>) -> bool {
        let at = place(symbol);
        let Some(owner) = self.owners.get(&(path, at.as_str())) else {
            return false;
        };
        let name = last_component(&symbol.name);
        let overrides = self.overrides.contains(&(path, at.as_str()));
        self.ancestors(owner).into_iter().any(|ancestor| {
            !self.types.contains(ancestor) && standard_requirements(ancestor).is_none_or(|names| names.contains(&name))
                || self.requirements.contains(&(ancestor, name)) && !pending.contains(ancestor)
                || overrides && ancestor != *owner && self.members.get(ancestor).is_some_and(|members| members.contains(name))
        })
    }

    /// `owner` and everything it inherits or conforms to.
    fn ancestors<'s>(&'s self, owner: &'s str) -> BTreeSet<&'s str> {
        let mut found = BTreeSet::from([owner]);
        let mut next = vec![owner];
        while let Some(name) = next.pop() {
            for parent in self.conforms.get(name).into_iter().flatten() {
                if found.insert(parent) {
                    next.push(parent);
                }
            }
        }
        found
    }
}
