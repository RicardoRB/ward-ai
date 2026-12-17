//! The user-defined explicit conversions of the project, and the casts that go through one and
//! then cast down to the written type.

use super::model::{Decl, Library};
use super::resolve::{Index, Where};

impl Index {
    /// Whether the cast of a value of the type `from` to the type `to` (both declared by the project)
    /// converts through an explicit operator of `from` to a base class of `to` and then casts down:
    /// no operator of `from` gives `to`, one gives exactly one proper base of `to`, and neither `to`
    /// nor a type it derives from declares an operator that could give `to` directly. A type with a
    /// base the project does not declare is left out, since that base may declare operators.
    pub fn hidden_cast(&self, from: &str, to: &str) -> bool {
        let project = |key: &str| self.decl(key).filter(|decl| decl.library == Library::Project && decl.arity == 0 && !self.is_open(key));
        let (Some(source), Some(target)) = (project(from), project(to)) else { return false };
        let bases = self.ancestors(to);
        let related = from == to || bases.iter().any(|b| b == from) || self.ancestors(from).iter().any(|b| b == to);
        let declares = |key: &str| self.decl(key).is_some_and(|decl| decl.parts.iter().any(|part| part.converts));
        if related || declares(to) || bases.iter().any(|b| declares(b)) {
            return false;
        }
        let gives = self.explicit_targets(from, source);
        !gives.iter().any(|g| g == to) && gives.iter().filter(|g| bases.contains(g)).count() == 1 && target.arity == 0
    }

    /// The types the explicit operators declared by the type `key` or what it derives from convert a `key` to.
    fn explicit_targets(&self, key: &str, decl: &Decl) -> Vec<String> {
        let mut owners = vec![(key.to_owned(), decl)];
        owners.extend(self.ancestors(key).into_iter().filter_map(|k| Some((k.clone(), self.decl(&k)?))));
        let mut found = Vec::new();
        for (owner, decl) in owners {
            for part in &decl.parts {
                let at = Where { levels: &part.levels, outer: &part.outer, own: None, type_params: &part.type_params, method_params: &[] };
                for conversion in part.conversions.iter().filter(|c| c.explicit) {
                    let from = conversion.from.as_ref().and_then(|written| self.resolve(written, &at)).and_then(|typed| typed.decl);
                    let to = conversion.to.as_ref().and_then(|written| self.resolve(written, &at)).and_then(|typed| typed.decl);
                    match (from, to) {
                        (Some(from), Some(to)) if from == key || from == owner => found.push(to),
                        // An operator that cannot be read may give any type: nothing is decided.
                        _ => return Vec::new(),
                    }
                }
            }
        }
        found
    }
}
