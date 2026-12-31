//! Which files of a project declare a `require` or `check`: a call of one of these names then need
//! not be the standard one, so it asserts nothing known.

use super::syntax::{child, children, text};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;

/// The names of the standard assertions.
pub(super) const ASSERTS: [&str; 2] = ["require", "check"];

/// The declarations of `require` and `check` of one file, or of all the files of a project.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Asserting {
    /// The packages that declare one at the top level, where a call of another file reaches it.
    pub(super) packages: BTreeSet<String>,
    /// Whether a class or object declares one that a call reaches through an implicit receiver.
    pub(super) members: bool,
}

impl Asserting {
    /// What the file of `tree`, in `package`, declares.
    pub(super) fn of_file(tree: &SyntaxNode, package: &str) -> Self {
        let mut found = Self::default();
        found.visit(tree, package, false);
        found
    }

    pub(super) fn add(&mut self, other: Self) {
        self.packages.extend(other.packages);
        self.members |= other.members;
    }

    fn visit(&mut self, node: &SyntaxNode, package: &str, member: bool) {
        match node.kind.as_str() {
            // What a body declares is seen only there, in the file that the lowering reads anyway.
            "functionDeclaration" => self.declared(node, package, member && takes_arguments(node)),
            "propertyDeclaration" => self.declared(child(node, "variableDeclaration").unwrap_or(node), package, member),
            "classParameter" => self.declared(node, package, true),
            kind => {
                let member = member || matches!(kind, "classDeclaration" | "objectDeclaration" | "companionObject");
                node.children.iter().for_each(|part| self.visit(part, package, member));
            }
        }
    }

    /// Records the declaration that `holder` names, at the top level or as a member.
    fn declared(&mut self, holder: &SyntaxNode, package: &str, as_member: bool) {
        let named = child(holder, "simpleIdentifier").or_else(|| child(holder, "identifier")).map(text).unwrap_or_default();
        if !ASSERTS.contains(&named.trim_matches('`')) {
            return;
        }
        if as_member {
            self.members = true;
        } else {
            self.packages.insert(package.to_owned());
        }
    }
}

/// A function without parameters cannot take the condition of an assertion.
fn takes_arguments(function: &SyntaxNode) -> bool {
    children(function, "functionValueParameters").iter().any(|list| child(list, "functionValueParameter").is_some())
}

/// Whether the text holds one of the names as a word, so only then the file is parsed for them.
pub(super) fn mentions(source: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    ASSERTS.iter().any(|name| {
        source.match_indices(name).any(|(at, _)| {
            !source[..at].chars().next_back().is_some_and(word) && !source[at + name.len()..].chars().next().is_some_and(word)
        })
    })
}
