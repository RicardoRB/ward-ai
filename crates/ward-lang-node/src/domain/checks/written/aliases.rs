//! The type aliases of the file, written out.

use super::Written;
use super::types::{array_of, members, union};
use crate::domain::checks::type_text::written_text;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::scope::BindingKind;

/// How deep an alias of aliases is followed.
const MAX_DEPTH: usize = 16;

impl Written<'_> {
    /// `ty` with the aliases of the file written out, for a type written inside another.
    #[must_use]
    pub(crate) fn written_out(&self, ty: &str) -> String {
        self.expanded(ty)
    }

    /// `ty` with the aliases of the file written out, as a member or as the element of an array.
    pub(super) fn expanded(&self, ty: &str) -> String {
        self.expand(ty, 0)
    }

    fn expand(&self, ty: &str, depth: usize) -> String {
        if depth >= MAX_DEPTH {
            return ty.to_owned();
        }
        let parts: Vec<String> = members(ty).into_iter().map(|member| self.expand_member(member, depth)).collect();
        union(parts.iter().map(String::as_str))
    }

    fn expand_member(&self, member: &str, depth: usize) -> String {
        if let Some(element) = member.strip_suffix("[]") {
            let (readonly, element) = match element.strip_prefix("readonly ") {
                Some(rest) => ("readonly ", rest),
                None => ("", element),
            };
            let inner = self.expand(super::types::ungrouped(element), depth + 1);
            return format!("{readonly}{}", array_of(&inner));
        }
        match self.alias(member) {
            Some(value) => self.expand(&written_text(value), depth + 1),
            None => member.to_owned(),
        }
    }

    /// The value of the alias `name`, when the file declares one alias and nothing else so named.
    fn alias(&self, name: &str) -> Option<&SyntaxNode> {
        let [value] = self.index.aliases.get(name)?.as_slice() else { return None };
        let imported = self.index.scopes.is_some_and(|scopes| {
            scopes.bindings().iter().any(|binding| binding.name == name && binding.kind == BindingKind::Import)
        });
        value.filter(|_| !imported)
    }
}
