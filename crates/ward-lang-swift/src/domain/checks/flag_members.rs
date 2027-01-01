//! The methods and properties of the types of the project, inherited ones included.
use super::flag_callers::{Index, enclosing_type};
use super::flag_facts::{Frame, Function};
use super::flag_types::agreed;

impl<'a> Index<'a> {
    /// The result of the method of the enclosing type, else of the global function, called `name`.
    pub(super) fn function_result(&self, name: &str, above: &[&Frame], depth: usize) -> Option<String> {
        if let Some(owner) = enclosing_type(above)
            && !self.methods(owner, name, depth).is_empty()
        {
            return self.method_result(owner, name, depth);
        }
        agreed(&self.named_functions(name).filter(|declared| declared.owner.is_none()).map(|declared| declared.result.clone()).collect::<Vec<_>>())
    }

    pub(super) fn method_result(&self, owner: &str, name: &str, depth: usize) -> Option<String> {
        agreed(&self.methods(owner, name, depth).iter().map(|declared| declared.result.clone()).collect::<Vec<_>>())
    }

    /// The declarations of method `name` that a value of type `owner` runs: its own, else those
    /// of the nearest types it inherits from. None for a type declared twice.
    pub(super) fn methods(&self, owner: &str, name: &str, depth: usize) -> Vec<&'a Function> {
        if self.declarations.get(owner).is_some_and(|count| *count > 1) {
            return Vec::new();
        }
        let own: Vec<&Function> = self.named_functions(name).filter(|declared| declared.owner.as_deref() == Some(owner)).collect();
        let Some(depth) = depth.checked_sub(1).filter(|_| own.is_empty()) else { return own };
        let mut inherited: Vec<&Function> = self.supertypes(owner).flat_map(|parent| self.methods(parent, name, depth)).collect();
        inherited.dedup_by(|a, b| std::ptr::eq(*a, *b));
        inherited
    }

    /// The types that `owner` or one of its extensions lists after its name.
    pub(super) fn supertypes(&self, owner: &str) -> impl Iterator<Item = &'a str> {
        self.types.get(owner).into_iter().flatten().flat_map(|declared| declared.supertypes.iter().map(String::as_str))
    }

    /// The type of the property `name` of `owner` or of a type it inherits from.
    pub(super) fn property(&self, owner: &str, name: &str, depth: usize) -> Option<String> {
        if !self.types.contains_key(owner) {
            return None;
        }
        if let Some(said) = self.properties.get(owner).and_then(|members| members.get(name)) {
            let within = Frame::Type((!owner.is_empty()).then(|| owner.to_owned()));
            return self.agreed_on(said.iter().copied(), &[&within], depth);
        }
        let depth = depth.checked_sub(1)?;
        agreed(&self.supertypes(owner).filter_map(|parent| self.property(parent, name, depth).map(Some)).collect::<Vec<_>>())
    }
}
