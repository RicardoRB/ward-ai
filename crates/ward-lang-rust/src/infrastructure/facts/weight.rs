//! How heavy a function body can be for the analyzer's type inference, read from the text alone.
//!
//! The inference asks each obligation it could not settle again at every expression. An integer
//! literal without a suffix under an operator stays unsettled, above all beside closures, so the
//! time of one body grows with the product of them. A body whose expansion holds too much of it is
//! given no type facts ([`large`](super::large)). Which bodies to count exactly is decided here by a
//! bound over the syntax and the macros of the project, which may only err by counting too many:
//! counting exactly needs the analyzer to expand the macros. Both decisions read texts only, never
//! time, memory, threads or the order of the questions.
//!
//! The read of one file is in `weight/read.rs`, the token trees of macros in `weight/tokens.rs`, the
//! form the cache keeps in `weight/encoded.rs` and the bound over the project in `weight/bound.rs`.
mod bound;
mod encoded;
mod read;
mod tokens;

pub(super) use bound::{Heavy, heavy};
pub(super) use read::Reader;
use std::collections::{BTreeMap, BTreeSet};

/// A body whose untyped integer literals and binary operations both pass this number is too heavy.
const PAIRED_LIMIT: u64 = 2000;

/// As is one whose paired number times its closures and one passes this.
const WITH_CLOSURES_LIMIT: u64 = 50_000;

/// A count that stands for anything: what a macro that cannot be bounded writes.
const INFINITE: u64 = u64::MAX;

/// What a macro that the project does not define may write beside its arguments.
const OUTSIDE: Weight = Weight { ints: 2, ops: 2, closures: 2, tokens: 0 };

/// Whether a body with `ints` untyped integer literals, `ops` binary operations and `closures`
/// closures is too heavy for the type inference.
pub(super) fn over(ints: u64, ops: u64, closures: u64) -> bool {
    let paired = ints.min(ops);
    paired > PAIRED_LIMIT || paired.saturating_mul(closures.saturating_add(1)) > WITH_CLOSURES_LIMIT
}

/// What a text writes: untyped integer literals, operators, closures and tokens.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
struct Weight {
    ints: u64,
    ops: u64,
    closures: u64,
    tokens: u64,
}

impl Weight {
    const UNBOUNDED: Self = Self { ints: INFINITE, ops: INFINITE, closures: INFINITE, tokens: INFINITE };

    fn zip(self, other: Self, join: fn(u64, u64) -> u64) -> Self {
        Self { ints: join(self.ints, other.ints), ops: join(self.ops, other.ops), closures: join(self.closures, other.closures), tokens: join(self.tokens, other.tokens) }
    }

    fn plus(self, other: Self) -> Self {
        self.zip(other, u64::saturating_add)
    }

    fn max(self, other: Self) -> Self {
        self.zip(other, std::cmp::Ord::max)
    }

    fn times(self, factor: u64) -> Self {
        self.zip(Self { ints: factor, ops: factor, closures: factor, tokens: factor }, u64::saturating_mul)
    }

    fn is_over(self) -> bool {
        over(self.ints, self.ops, self.closures)
    }
}

/// A stretch of tokens: a body, the arguments of a macro call, an arm of a macro or a repetition.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
struct Piece {
    own: Weight,
    /// The uses of metavariables, by how many repetitions deeper they are used than bound.
    vars: BTreeMap<u32, u64>,
    calls: Vec<Call>,
    /// The repetitions written `$( .. )*` or `$( .. )+`.
    groups: Vec<Piece>,
}

impl Piece {
    /// What the text writes: its own tokens, its repetitions once each and the arguments of its
    /// calls, each call with what a macro outside the project may write beside them.
    fn written(&self) -> Weight {
        let calls = self.calls.iter().map(|call| call.args.written().plus(OUTSIDE));
        calls.chain(self.groups.iter().map(Piece::written)).fold(self.own, Weight::plus)
    }
}

/// A macro call; a macro that the text does not name has an empty name.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Call {
    name: String,
    args: Piece,
}

/// A body of a function, constant or static that could be too heavy.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Body {
    /// Where the item starts in its file.
    start: u32,
    /// The digest of the text of an item that has an `include!`, else 0.
    include: u64,
    piece: Piece,
    /// The names the body mentions, as positions in the sorted names its file spells.
    names: Vec<u32>,
}

/// Whether `text` is a keyword whose block the analyzer lowers as a closure.
fn starts_a_coroutine(text: &str) -> bool {
    matches!(text, "async" | "gen")
}

/// What one file says about the weight of the bodies of the project.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub(super) struct Texts {
    /// The arms of the macros the file defines, by name.
    macros: BTreeMap<String, Vec<Piece>>,
    /// The names that `use` gives to another name.
    aliases: BTreeSet<(String, String)>,
    /// Whether the file defines a macro whose name a metavariable gives.
    dynamic_names: bool,
    bodies: Vec<Body>,
    /// Where each other body that calls a macro starts: a candidate only once the project gives a
    /// name of [`STANDARD`] to a macro of its own.
    standard: Vec<u32>,
}

/// The macros of the standard library that a body is not counted for: each writes little beside its
/// arguments.
const STANDARD: [&str; 33] = [
    "assert", "assert_eq", "assert_ne", "debug_assert", "debug_assert_eq", "debug_assert_ne", "format", "format_args", "print", "println", "eprint", "eprintln", "panic", "vec", "write", "writeln", "matches",
    "todo", "unreachable", "unimplemented", "concat", "env", "option_env", "include_str", "include_bytes", "stringify", "line", "column", "file", "cfg", "dbg", "thread_local", "module_path",
];

#[cfg(test)]
mod tests;
