//! The bound of the expansion of each body over the macros of the whole project. A macro is known
//! by the last segment of its name, so several of a name give the heaviest of their arms.
use super::{Call, Piece, STANDARD, Texts, Weight};
use crate::infrastructure::facts::surface::Fnv;
use std::collections::{BTreeMap, BTreeSet};

/// How many calls the bound of one body follows before it takes the body for unbounded.
const STEPS: u32 = 20_000;

/// What a macro that the project does not define may write beside its arguments.
const OUTSIDE: Weight = Weight { ints: 2, ops: 2, closures: 2, tokens: 0 };

/// The bodies of one file that can be too heavy: where each starts, and one digest of their texts.
#[derive(Default)]
pub(in crate::infrastructure::facts) struct Heavy {
    pub(in crate::infrastructure::facts) starts: Vec<u32>,
    pub(in crate::infrastructure::facts) digest: u64,
}

/// The definitions of the project.
struct Macros<'a> {
    arms: BTreeMap<&'a str, Vec<&'a Piece>>,
    aliases: BTreeMap<&'a str, Vec<&'a str>>,
    dynamic_names: bool,
}

/// The bodies of each file of `files` (by path) whose expansion can be too heavy.
pub(in crate::infrastructure::facts) fn heavy<'a>(files: impl Iterator<Item = (&'a str, &'a Texts)> + Clone) -> BTreeMap<String, Heavy> {
    let macros = Macros::of(files.clone().map(|(_, texts)| texts));
    let found = files.filter_map(|(path, texts)| {
        let mut heavy = Heavy::default();
        let mut digest = Fnv::default();
        for body in texts.bodies.iter().filter(|body| macros.bound(&body.piece).is_over()) {
            heavy.starts.push(body.start);
            digest.number(body.digest);
        }
        heavy.digest = digest.value();
        (!heavy.starts.is_empty()).then(|| (path.to_owned(), heavy))
    });
    found.collect()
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
        Expansion { macros: self, steps: 0, inside: BTreeSet::new() }.expand(piece, Weight::default())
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

/// What the text of `piece` writes, the arguments of its calls and its repetitions once each.
fn written(piece: &Piece) -> Weight {
    let calls = piece.calls.iter().map(|call| written(&call.args));
    calls.chain(piece.groups.iter().map(written)).fold(piece.own, Weight::plus)
}

impl<'a> Expansion<'a> {
    /// What `piece` expands to when the arguments of the macro it is an arm of weigh `args`.
    fn expand(&mut self, piece: &Piece, args: Weight) -> Weight {
        let repeats = args.tokens.max(1);
        let mut total = piece.own;
        for (&extra, &uses) in &piece.vars {
            total = total.plus(args.times(repeats.saturating_pow(extra).saturating_mul(uses)));
        }
        for group in &piece.groups {
            total = total.plus(self.expand(group, args).times(repeats));
        }
        for call in &piece.calls {
            total = total.plus(self.call(call, args));
        }
        total
    }

    fn call(&mut self, call: &Call, args: Weight) -> Weight {
        self.steps = self.steps.saturating_add(1);
        if self.steps > STEPS || call.name.is_empty() || call.name == "include" {
            return Weight::UNBOUNDED;
        }
        let given = written(&call.args).max(self.expand(&call.args, args));
        let defined = self.macros.defined(&call.name);
        if defined.is_empty() {
            let unknown = self.macros.dynamic_names && !STANDARD.contains(&call.name.as_str());
            return if unknown { Weight::UNBOUNDED } else { given.plus(OUTSIDE) };
        }
        defined.into_iter().fold(Weight::default(), |heaviest, name| heaviest.max(self.arms(name, given)))
    }

    /// The heaviest of the arms of `name`; unbounded for a macro that expands itself.
    fn arms(&mut self, name: &'a str, args: Weight) -> Weight {
        if !self.inside.insert(name) {
            return Weight::UNBOUNDED;
        }
        let macros = self.macros;
        let heaviest = macros.arms[name].iter().fold(Weight::default(), |heaviest, arm| heaviest.max(self.expand(arm, args)));
        self.inside.remove(name);
        heaviest
    }
}
