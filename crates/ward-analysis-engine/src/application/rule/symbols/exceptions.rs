//! The project classes that are builtin exceptions, whose base reads an attribute that their code
//! need not read.

use super::owners::{Owners, heirs_of, last_part};
use super::reads::Hierarchy;
use std::collections::{HashMap, HashSet};

// The builtin exceptions that read one attribute of a class that derives from them.
pub(super) const EXCEPTION_BASES: [&str; 2] = ["Exception", "BaseException"];
const EXCEPTION_ATTRIBUTE: &str = "args";

/// The classes that derive from a builtin exception, directly or through project classes.
#[derive(Default)]
pub(super) struct Exceptions<'a> {
    classes: HashSet<&'a str>,
}

impl<'a> Exceptions<'a> {
    pub(super) fn of(owners: &Owners<'a>, bases: &HashMap<&'a str, Vec<&'a str>>, hierarchy: &Hierarchy<'a>) -> Self {
        Self { classes: heirs_of(owners, bases, hierarchy, |base| EXCEPTION_BASES.contains(&base)) }
    }

    /// Whether a builtin base of the object that `detail` names reads the attribute `name`: an
    /// exception gets its text from `args`.
    pub(super) fn base_reads(&self, owners: &Owners<'a>, name: &str, detail: &str) -> bool {
        name == EXCEPTION_ATTRIBUTE && detail.split_once(':').is_some_and(|(_, object)| self.holds(owners, object))
    }

    /// An imported name can be an instance that a module binds.
    fn holds(&self, owners: &Owners<'a>, object: &str) -> bool {
        self.classes.contains(last_part(object))
            || owners.instance(object).is_some_and(|found| found.types.iter().any(|class| self.classes.contains(class)))
    }
}
