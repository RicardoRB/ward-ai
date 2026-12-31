//! What a call reaches that another file of the project declares.
use super::callee::{Args, Signature};
use super::visibility::File;

impl File<'_> {
    /// The constructors or member functions `name` of the class `holder` of another file that
    /// accept `args`.
    pub(super) fn members_elsewhere(&self, holder: &str, name: &str, args: &Args) -> Vec<Signature> {
        let declared = self.types.callables(holder, name).iter().map(Signature::of);
        declared.filter(|signature| signature.accepts(args)).collect()
    }

    /// The top-level functions and the constructors of other files that a call of `name` without a
    /// receiver reaches and that accept `args`: the one that `imported` names, else those of the
    /// package of the file, else those of the packages it imports all of.
    pub(super) fn top_level_elsewhere(&self, name: &str, imported: Option<&str>, args: &Args) -> Vec<Signature> {
        if let Some(path) = imported {
            let (package, declared) = path.rsplit_once('.').unwrap_or(("", path));
            return self.named_in(package, declared, args);
        }
        let own = self.named_in(&self.package, name, args);
        if !own.is_empty() {
            return own;
        }
        self.stars.iter().flat_map(|package| self.named_in(package, name, args)).collect()
    }

    /// The functions `name` of `package` and the constructors of its class `name`. An extension is
    /// left out: a call without a receiver does not reach it unless one is implicit, whose type is
    /// not read here.
    fn named_in(&self, package: &str, name: &str, args: &Args) -> Vec<Signature> {
        let class = if package.is_empty() { name.to_owned() } else { format!("{package}.{name}") };
        let functions = self.types.callables(package, name).iter().filter(|callable| !callable.extension);
        let mut found: Vec<Signature> = functions.map(Signature::of).filter(|signature| signature.accepts(args)).collect();
        found.extend(self.members_elsewhere(&class, "<init>", args));
        found
    }
}
