//! What one use of a digest does with it, read from the syntax around a value. The value is a call
//! that makes a digest, or a read of a variable that holds one. The use is found by climbing from
//! the value through what only carries it on (a conversion, a slice, a string that is built with
//! it, an assignment to a plain name) to the first thing that does something with it: a call, a
//! comparison, a return, a store. Anything not recognised is [`Kind::Unknown`], so a use is never
//! taken for harmless by default.
//!
//! shortcut: callees are told by their written text (`os.path.join`, `hmac.compare_digest`), not
//! by the import that binds them; upgrade by resolving the callee through the scopes.

mod chains;
mod climb;
mod tree;

use ward_analysis_api::domain::ir::{Span, SyntaxNode};

const NO_CALL: &str = "a call that is not in the tree";

/// The classes of use, from harmless to unseen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The digest is fed data, assigned to a variable (its reads are uses of their own) or dropped.
    Neutral,
    /// The digest only names or keys something: a file name, a path, a key of a mapping.
    Benign,
    /// The digest is compared, or is an input of an authentication function.
    Security,
    /// The digest is returned, so its callers decide what it is for.
    Escape,
    /// The digest goes where the analysis does not follow it.
    Unknown,
}

/// What one use of a digest does with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestUse {
    /// The class of the use.
    pub kind: Kind,
    /// What the use is, for a message; empty when there is nothing to say.
    pub detail: String,
}

impl DigestUse {
    pub(super) fn of(kind: Kind, detail: &str) -> Self {
        Self {
            kind,
            detail: detail.to_owned(),
        }
    }
}

/// Classifies the use of the value that a call returns; `site` is the span of the callee.
#[must_use]
pub fn of_call(root: &SyntaxNode, site: Span) -> DigestUse {
    let mut path = Vec::new();
    let call = if tree::path_to_call(root, site, &mut path) {
        call_index(&path, site)
    } else {
        None
    };
    let Some(call) = call else {
        return in_string(root, site, &mut path);
    };
    match chains::walk(&path, path.len() - 1, call + 1) {
        climb::Step::Done(done) => done,
        climb::Step::Up(next) => climb::climb(&path, next),
    }
}

/// A call in a replacement field of an f-string is not in the tree: the string token holds it, so
/// its digest is used as that string is.
fn in_string<'t>(root: &'t SyntaxNode, site: Span, path: &mut Vec<&'t SyntaxNode>) -> DigestUse {
    path.clear();
    if tree::path_to_read(root, site, path) {
        climb::climb(path, path.len() - 1)
    } else {
        DigestUse::of(Kind::Unknown, NO_CALL)
    }
}

/// The text of the arguments of the call whose callee is at `site`, such as `(x,usedforsecurity=False)`;
/// empty when the call is not found.
#[must_use]
pub fn call_arguments_text(root: &SyntaxNode, site: Span) -> String {
    let mut path = Vec::new();
    if !tree::path_to_call(root, site, &mut path) {
        return String::new();
    }
    call_index(&path, site).map_or_else(String::new, |call| {
        let parts = &path[path.len() - 1].children;
        tree::tokens(&parts[call..=call])
    })
}

/// The index of the call trailer that follows the callee, in the atom_expr that ends the path.
fn call_index(path: &[&SyntaxNode], site: Span) -> Option<usize> {
    let parts = &path[path.len() - 1].children;
    (1..parts.len()).find(|index| {
        tree::is_call_trailer(&parts[*index]) && parts[*index].span.start_offset() >= site.end_offset()
    })
}

/// Classifies the use of the variable read at `read`.
#[must_use]
pub fn of_read(root: &SyntaxNode, read: Span) -> DigestUse {
    let mut path = Vec::new();
    if tree::path_to_read(root, read, &mut path) {
        climb::climb(&path, path.len() - 1)
    } else {
        DigestUse::of(Kind::Unknown, "a read that is not in the tree")
    }
}
