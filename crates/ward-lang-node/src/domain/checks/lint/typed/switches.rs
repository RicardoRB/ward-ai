//! The typed check of switch statements over an enum: a member without a case.

use super::{TypedFind, type_of};
use crate::domain::checks::lint::text::{children_of, nodes_of, text_of};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeKind, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports a `switch` on a value of an enum type, without a `default` clause, that has no case
/// for some member of the enum. A case that is not `Enum.Member` makes the switch unknown.
#[derive(Debug, Clone)]
pub struct SwitchExhaustivenessCheck {
    message: String,
}

impl SwitchExhaustivenessCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// Whether the switch has members of its enum that no case names.
fn misses_members(types: &UnitTypeFacts, switch: &SyntaxNode) -> bool {
    let Some(subject) = children_of(switch, "expressionSequence").first().and_then(|sequence| sequence.children.first()) else {
        return false;
    };
    let Some(block) = children_of(switch, "caseBlock").into_iter().next() else {
        return false;
    };
    if !children_of(block, "defaultClause").is_empty() {
        return false;
    }
    let is_enum = types.shape_of(&subject.span).is_some_and(|shape| shape.kind == TypeKind::Enum);
    let (Some(ty), Some(members)) = (type_of(types, subject).filter(|ty| ty.array_depth == 0), types.members_of(&subject.span)) else {
        return false;
    };
    if !is_enum || members.fields.is_empty() {
        return false;
    }
    let prefix = format!("{}.", ty.name);
    let labels: Vec<String> = children_of(block, "caseClauses")
        .into_iter()
        .flat_map(|clauses| children_of(clauses, "caseClause"))
        .filter_map(|clause| children_of(clause, "expressionSequence").first().map(|label| text_of(label)))
        .collect();
    if labels.iter().any(|label| !label.starts_with(&prefix)) {
        return false;
    }
    members.fields.iter().any(|field| !labels.contains(&format!("{prefix}{}", field.name)))
}

impl TypedFind for SwitchExhaustivenessCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Shape, FactKind::Members]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, "switchStatement")
            .into_iter()
            .filter(|switch| misses_members(types, switch))
            .map(|switch| RuleMatch::at(switch.span, self.message.clone()))
            .collect()
    }
}
