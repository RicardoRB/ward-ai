//! What the project says the type of an expression is, for `flag_callers`. A type is its name,
//! `[Name]` for an array and `->Name` for a function; an expression with no certain type has none.
//! `flag_members` reads the members of a type and `flag_names` what declares a name.
use super::flag_callers::{Index, enclosing_type};
use super::flag_facts::{Expr, Frame, Receiver};

/// The names, calls and supertypes followed to reach a type, at most.
pub(super) const DEPTH: usize = 6;

/// The one type all of `found` give, if every one gives it.
pub(super) fn agreed(found: &[Option<String>]) -> Option<String> {
    let first = found.first()?.clone()?;
    found.iter().all(|other| other.as_deref() == Some(first.as_str())).then_some(first)
}

impl Index<'_> {
    /// The type of `value`, read where the frames `above` it stand.
    pub(super) fn type_of(&self, value: &Expr, above: &[&Frame], depth: usize) -> Option<String> {
        match value {
            Expr::Unknown => None,
            Expr::SelfType => enclosing_type(above).map(str::to_owned),
            Expr::Name(name) => self.named(name, above, depth),
            Expr::ClosureWritten(result) => Some(format!("->{result}")),
            Expr::Closure(body) => Some(format!("->{}", self.type_of(body, above, depth)?)),
            Expr::Member(receiver, member) => {
                let owner = self.holder(receiver, above, depth)?;
                // The property may be created from itself, as in `let shared = Panel.shared`.
                self.property(&owner, member, depth.checked_sub(1)?)
            }
            Expr::CalledMember(receiver, name) => {
                let owner = self.holder(receiver, above, depth)?;
                if name == "init" { Some(owner) } else { self.method_result(&owner, name, depth) }
            }
            Expr::Called(name, callee) => self.called_result(name.as_deref(), callee, above, depth),
        }
    }

    /// The type `receiver` names, or the type of its value.
    fn holder(&self, receiver: &Receiver, above: &[&Frame], depth: usize) -> Option<String> {
        self.type_name_of(receiver).map(str::to_owned).or_else(|| self.type_of(&receiver.1, above, depth))
    }

    /// The type of the project that `receiver` is the name of.
    pub(super) fn type_name_of<'r>(&self, receiver: &'r Receiver) -> Option<&'r str> {
        receiver.0.as_deref().filter(|name| self.types.contains_key(name))
    }

    /// The type that a call of `callee`, called `name`, gives.
    fn called_result(&self, name: Option<&str>, callee: &Expr, above: &[&Frame], depth: usize) -> Option<String> {
        if let Some(name) = name.filter(|name| self.types.contains_key(name)) {
            return Some(name.to_owned());
        }
        if let Some(value) = self.type_of(callee, above, depth) {
            return value.strip_prefix("->").map(str::to_owned);
        }
        self.function_result(name?, above, depth)
    }
}
