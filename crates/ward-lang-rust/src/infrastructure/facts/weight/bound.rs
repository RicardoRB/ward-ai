//! The bound of the expansion of each body over the macros of the whole project. A macro is known
//! by the last segment of its name, so several of a name give the heaviest of their arms.
use super::{Call, OUTSIDE, Piece, STANDARD, Texts, Weight};
use crate::infrastructure::facts::surface::Fnv;
use std::collections::{BTreeMap, BTreeSet};

/// How many calls the bound of one body follows before it takes the body for unbounded.
const STEPS: u32 = 20_000;

/// The bodies of one file that can be too heavy.
#[derive(Default)]
pub(in crate::infrastructure::facts) struct Heavy {
    /// Where each starts.
    pub(in crate::infrastructure::facts) starts: Vec<u32>,
    /// The digest of the texts of those with an `include!`, else 0: what they hide of the included
    /// file depends on whether they are left out.
    pub(in crate::infrastructure::facts) include: u64,
    /// The names of the file that each body mentions, by where it starts. The names of a body that is
    /// a candidate only for a macro named like one of the standard library are not kept.
    names: BTreeMap<u32, BTreeSet<String>>,
}

impl Heavy {
    /// Whether the body that starts at `start` may mention `name`, which the file spells.
    pub(in crate::infrastructure::facts) fn mentions(&self, start: u32, name: &str) -> bool {
        self.names.get(&start).is_none_or(|names| names.contains(name))
    }
}

/// The definitions of the project.
struct Macros<'a> {
    arms: BTreeMap<&'a str, Vec<&'a Piece>>,
    aliases: BTreeMap<&'a str, Vec<&'a str>>,
    dynamic_names: bool,
}

/// The bodies of each file of `files` (by path, with the names it spells) whose expansion can be too
/// heavy.
pub(in crate::infrastructure::facts) fn heavy<'a>(files: impl Iterator<Item = (&'a str, &'a Texts, &'a BTreeSet<String>)> + Clone) -> BTreeMap<String, Heavy> {
    let macros = Macros::of(files.clone().map(|(_, texts, _)| texts));
    let shadowed = files.clone().any(|(_, texts, _)| takes_a_standard_name(texts));
    let found = files.filter_map(|(path, texts, spelled)| {
        let heavy = of_file(&macros, shadowed, texts, spelled);
        (!heavy.starts.is_empty()).then(|| (path.to_owned(), heavy))
    });
    found.collect()
}

fn of_file<'a>(macros: &'a Macros<'a>, shadowed: bool, texts: &Texts, spelled: &BTreeSet<String>) -> Heavy {
    let spelled: Vec<&String> = spelled.iter().collect();
    let mut heavy = Heavy::default();
    let mut include = Fnv::default();
    for body in texts.bodies.iter().filter(|body| macros.bound(&body.piece).is_over()) {
        heavy.starts.push(body.start);
        let names = body.names.iter().filter_map(|&position| spelled.get(position as usize).map(|name| (*name).clone()));
        heavy.names.insert(body.start, names.collect());
        if body.include != 0 {
            include.number(body.include);
            heavy.include = include.value();
        }
    }
    if shadowed && !texts.standard.is_empty() {
        heavy.starts.extend_from_slice(&texts.standard);
        heavy.starts.sort_unstable();
    }
    heavy
}

/// Whether the file defines or imports a macro under the name of one of the standard library.
fn takes_a_standard_name(texts: &Texts) -> bool {
    let defined = texts.macros.keys().map(String::as_str);
    let imported = texts.aliases.iter().map(|(given, _)| given.as_str());
    defined.chain(imported).any(|name| STANDARD.contains(&name))
}

/// The state of the bound of one body.
struct Expansion<'a> {
    macros: &'a Macros<'a>,
    steps: u32,
    /// The macros being expanded.
    inside: BTreeSet<&'a str>,
}

impl<'a> Macros<'a> {
    fn of(files: impl Iterator<Item = &'a Texts>) -> Self {
        let mut macros = Self { arms: BTreeMap::new(), aliases: BTreeMap::new(), dynamic_names: false };
        for texts in files {
            macros.dynamic_names |= texts.dynamic_names;
            texts.macros.iter().for_each(|(name, arms)| macros.arms.entry(name).or_default().extend(arms));
            texts.aliases.iter().for_each(|(given, named)| macros.aliases.entry(given).or_default().push(named));
        }
        macros
    }

    fn bound(&'a self, piece: &Piece) -> Weight {
        Expansion { macros: self, steps: 0, inside: BTreeSet::new() }.expand(piece, Weight::default(), 0)
    }

    /// The names of the project's macros that `name` can stand for.
    fn defined(&'a self, name: &str) -> Vec<&'a str> {
        let mut seen: BTreeSet<&str> = BTreeSet::new();
        let mut pending = vec![name];
        let mut found = Vec::new();
        while let Some(name) = pending.pop() {
            if let Some((&known, _)) = self.arms.get_key_value(name) {
                found.push(known);
            }
            for &target in self.aliases.get(name).into_iter().flatten() {
                if seen.insert(target) {
                    pending.push(target);
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

impl<'a> Expansion<'a> {
    /// What `piece`, `depth` repetitions deep, expands to when the arguments of the macro it is an
    /// arm of weigh `args`. What the piece writes itself is repeated with the repetitions around it.
    /// All the instances of a metavariable together are at most the arguments, so its uses are only
    /// repeated by the repetitions deeper than the one that binds it.
    fn expand(&mut self, piece: &Piece, args: Weight, depth: u32) -> Weight {
        let repeats = args.tokens.max(1);
        let around = repeats.saturating_pow(depth);
        let mut total = piece.own.times(around);
        for (&extra, &uses) in &piece.vars {
            total = total.plus(args.times(repeats.saturating_pow(extra).saturating_mul(uses)));
        }
        for group in &piece.groups {
            total = total.plus(self.expand(group, args, depth.saturating_add(1)));
        }
        for call in &piece.calls {
            total = total.plus(self.call(call, args).times(around));
        }
        total
    }

    fn call(&mut self, call: &Call, args: Weight) -> Weight {
        self.steps = self.steps.saturating_add(1);
        if self.steps > STEPS || call.name.is_empty() || call.name == "include" {
            return Weight::UNBOUNDED;
        }
        let given = call.args.written().max(self.expand(&call.args, args, 0));
        let defined = self.macros.defined(&call.name);
        if defined.is_empty() {
            let unknown = self.macros.dynamic_names && !STANDARD.contains(&call.name.as_str());
            return if unknown { Weight::UNBOUNDED } else { given.plus(OUTSIDE) };
        }
        // The standard library or a dependency may define the name too, and be the macro meant.
        defined.into_iter().fold(given.plus(OUTSIDE), |heaviest, name| heaviest.max(self.arms(name, given)))
    }

    /// The heaviest of the arms of `name`; unbounded for a macro that expands itself.
    fn arms(&mut self, name: &'a str, args: Weight) -> Weight {
        if !self.inside.insert(name) {
            return Weight::UNBOUNDED;
        }
        let macros = self.macros;
        let heaviest = macros.arms[name].iter().fold(Weight::default(), |heaviest, arm| heaviest.max(self.expand(arm, args, 0)));
        self.inside.remove(name);
        heaviest
    }
}
