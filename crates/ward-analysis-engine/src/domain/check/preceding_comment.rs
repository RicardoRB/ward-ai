//! Reports declarations with no comment just before them, as `PrecedingCommentCheck` does.
use super::declaration::{modifiers, previous_sibling};
use super::walk::{COMMENT_KIND, Visit, visits};
use super::RuleCheck;
use crate::domain::rule::RuleMatch;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};

/// Parents whose members are public without saying so.
const IMPLICITLY_PUBLIC_PARENTS: [&str; 2] = ["interfaceDeclaration", "annotationTypeDeclaration"];

/// The check.
pub struct PrecedingCommentCheck {
    /// The declaration kinds.
    pub kinds: BTreeSet<String>,
    /// The kinds of the modifier wrappers.
    pub modifier_kinds: BTreeSet<String>,
    /// A modifier a declaration must have to be checked.
    pub required: Option<String>,
    /// A modifier that exempts a declaration.
    pub excluded: Option<String>,
    /// An annotation (`@` then this name among the modifiers) that exempts a declaration.
    pub exempt_annotation: Option<String>,
    /// The message.
    pub message: String,
}

impl PrecedingCommentCheck {
    fn effective(&self, visit: &Visit) -> Vec<String> {
        let mut found = modifiers(visit, &self.modifier_kinds);
        let in_interface = visit
            .ancestors
            .iter()
            .rev()
            .find(|ancestor| self.kinds.contains(ancestor.kind.as_str()))
            .is_some_and(|parent| IMPLICITLY_PUBLIC_PARENTS.contains(&parent.kind.as_str()));
        if in_interface {
            found.push("public".to_owned());
        }
        found
    }

    fn admits(&self, modifiers: &[String]) -> bool {
        self.required.as_ref().is_none_or(|required| modifiers.contains(required))
            && !self.excluded.as_ref().is_some_and(|excluded| modifiers.contains(excluded))
    }

    fn exempt(&self, modifiers: &[String]) -> bool {
        self.exempt_annotation
            .as_ref()
            .is_some_and(|name| modifiers.windows(2).any(|pair| pair[0] == "@" && pair[1] == *name))
    }

    /// Whether an enclosing declaration lacks the required modifier, so this one is hidden too.
    fn enclosed_by_hidden(&self, visit: &Visit) -> bool {
        let Some(required) = &self.required else {
            return false;
        };
        visit.ancestors.iter().enumerate().any(|(index, ancestor)| {
            let outer = Visit { node: ancestor, ancestors: visit.ancestors[..index].to_vec() };
            self.kinds.contains(ancestor.kind.as_str()) && !self.effective(&outer).contains(required)
        })
    }
}

impl RuleCheck for PrecedingCommentCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let message = self.message.replace("{value}", "").replace("{max}", "");
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter(|visit| {
                let own = modifiers(visit, &self.modifier_kinds);
                self.admits(&self.effective(visit))
                    && !self.exempt(&own)
                    && !self.enclosed_by_hidden(visit)
                    && !previous_sibling(visit, &self.modifier_kinds).is_some_and(|sibling| sibling.kind == COMMENT_KIND)
            })
            .map(|visit| RuleMatch::at(visit.node.span, message.clone()))
            .collect()
    }

    fn node_kinds(&self) -> BTreeSet<String> {
        self.kinds.clone()
    }
}
