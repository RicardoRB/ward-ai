//! What `flag_callers` keeps of one file in place of its tree: what the file declares, what each
//! declaration says about the type of a name, and its calls with a literal.

use super::over_facts::Place;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an expression says about its type, down to the names that only the project can resolve.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Expr {
    /// Nothing gives this expression a type.
    Unknown,
    /// `self`.
    SelfType,
    /// A plain name.
    Name(String),
    /// A closure that writes its result.
    ClosureWritten(String),
    /// A closure whose one expression gives its result.
    Closure(Box<Expr>),
    /// `receiver.member`.
    Member(Box<Receiver>, String),
    /// `receiver.name(..)`.
    CalledMember(Box<Receiver>, String),
    /// Any other call: the plain name it calls, if that is what it calls, and the callee.
    Called(Option<String>, Box<Expr>),
}

/// What stands before a member: the name it is, if it is a single one that may name a type, and its
/// value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Receiver(pub Option<String>, pub Expr);

/// A node around a place that changes what a name there means, outermost first in a list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Frame {
    /// A type declaration or an extension, with the name of the type.
    Type(Option<String>),
    /// A function or an initializer, by its place in [`FlagFacts::scopes`].
    Scope(usize),
    Closure,
    /// An expression; the receiver when it calls a method that hands each element to a closure.
    Postfix(Option<Box<Expr>>),
}

/// What one declaration of a name says about its type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Says {
    Nothing,
    Written(String),
    /// A closure parameter: the element of the array whose method takes the closure, read with
    /// these frames around the declaration.
    Element(Vec<Frame>),
    /// The type of the value the name is created from.
    Value(Expr),
}

/// What each name is declared as, every different way once.
pub(super) type Binders = BTreeMap<String, Vec<Says>>;

/// How an argument reads as a `Bool` literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Literal {
    Other,
    /// The text is `true` or `false`, without a literal node.
    Text,
    Boolean,
}

/// The label of an argument and how its value reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Argument(pub Option<String>, pub Literal);

/// What a call has to match to pass a literal for a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Slot {
    /// The position of the parameter.
    pub at: usize,
    /// The external name of the parameter, `_` for none.
    pub external: String,
    /// Whether no parameter before it has a default, so its position is certain.
    pub leading_plain: bool,
}

/// One declaration or extension of a type.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct TypeFacts {
    pub name: String,
    /// Whether it declares the type; an extension does not.
    pub declares: bool,
    pub supertypes: Vec<String>,
}

/// A function declaration: the type that holds it (none for a global one), whether it is a type
/// method and the type it returns.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Function {
    pub name: String,
    pub owner: Option<String>,
    pub is_static: bool,
    pub result: Option<String>,
}

/// A flag parameter of the file.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct FlagParameter {
    pub method: String,
    /// The place of its function in [`FlagFacts::functions`].
    pub own: Option<usize>,
    pub slot: Slot,
    pub called_here: bool,
    /// The local name of the parameter and where it stands.
    pub local: String,
    pub place: Place,
}

/// A call that passes a literal.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Call {
    pub method: String,
    pub arguments: Vec<Argument>,
    /// A call of a local that holds the method, which takes no labels.
    pub through_value: bool,
    pub super_call: bool,
    /// Whether the receiver is `self`, and what it is; none for `name(..)`.
    pub receiver: Option<(bool, Receiver)>,
    pub above: Vec<Frame>,
}

/// What one file contributes to the check.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlagFacts {
    /// In document order, as are the functions.
    pub(super) types: Vec<TypeFacts>,
    pub(super) functions: Vec<Function>,
    pub(super) flags: Vec<FlagParameter>,
    pub(super) calls: Vec<Call>,
    /// What the members of each type declare.
    pub(super) properties: BTreeMap<String, Binders>,
    /// What the global constants and variables declare.
    pub(super) globals: Binders,
    /// What the functions and initializers that a frame names declare.
    pub(super) scopes: Vec<Binders>,
}

impl FlagFacts {
    /// Moves the scopes that the frames name up by `base`, to their places among those of the
    /// files before this one.
    pub(super) fn renumber(&mut self, base: usize) {
        for call in &mut self.calls {
            renumber(&mut call.above, base);
        }
        let tables = self.properties.values_mut().chain(&mut self.scopes).chain([&mut self.globals]);
        for says in tables.flat_map(BTreeMap::values_mut).flatten() {
            if let Says::Element(frames) = says {
                renumber(frames, base);
            }
        }
    }
}

fn renumber(frames: &mut [Frame], base: usize) {
    for frame in frames {
        if let Frame::Scope(scope) = frame {
            *scope += base;
        }
    }
}
