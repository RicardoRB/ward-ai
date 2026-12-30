//! Who the object is that an expression or an assignment target spells. An attribute of exactly
//! `self` or `cls` in a class is `self:<class>` or `cls:<class>`, and one of `self.__class__` is
//! `cls:<class>`, so that the join knows which class's attributes someone reads by name at run time
//! ([`super::reads`]). Every other object is named as [`super::owners`] says.

use super::owners::{OWNER, Owners, UNKNOWN};
use crate::domain::syntax::{text, tokens};
use ward_analysis_api::domain::ir::SyntaxNode;

/// The object of the class around the code, and that class itself.
const SELF: &str = "self:";
const CLS: &str = "cls:";
/// The parts of `target . name`.
const DOTTED_TAIL: usize = 2;

/// The detail of an attribute stored on `target`, whose root is not `self` or `cls`.
pub(super) fn holder_of(owners: &Owners<'_>, target: &SyntaxNode) -> String {
    let words: Vec<&str> = tokens(target).into_iter().map(text).collect();
    owners.holder(&words[..words.len().saturating_sub(DOTTED_TAIL)])
}

/// The detail of an attribute stored on exactly `self`, `cls` or `self.__class__` inside a class.
pub(super) fn own_detail(owners: &Owners<'_>, target: &[&str]) -> Option<String> {
    match target {
        [root @ ("self" | "cls"), ".", _] => own_object(owners, root),
        ["self", ".", "__class__", ".", _] => own_object(owners, "cls"),
        _ => None,
    }
}

fn own_object(owners: &Owners<'_>, root: &str) -> Option<String> {
    let prefix = if root == "cls" { CLS } else { SELF };
    owners.class().map(|class| format!("{prefix}{class}"))
}

/// Who the object is that `words` spell, for a read of its attributes; none when nobody can name it.
pub(super) fn object(owners: &Owners<'_>, words: &[&str]) -> Option<String> {
    match words {
        [root @ ("self" | "cls")] if owners.class().is_some() => own_object(owners, root),
        ["super", "(", .., ")"] => own_object(owners, "self"),
        ["type", "(", inner @ .., ")"] | [inner @ .., ".", "__class__"] => object(owners, inner).and_then(|found| class_of(&found)),
        _ => {
            let found = owners.holder(words);
            (found != UNKNOWN).then_some(found)
        }
    }
}

/// The class of the object that `detail` names, when it names one.
fn class_of(detail: &str) -> Option<String> {
    [SELF, CLS, OWNER].iter().find_map(|prefix| detail.strip_prefix(prefix)).map(|class| format!("{CLS}{class}"))
}
