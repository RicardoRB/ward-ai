//! A member of a class body that has one of the given annotations, all of the required modifiers
//! and none of the forbidden ones. Annotations are matched by simple name.
use super::jsyntax::annotations_of;
use super::members::MEMBER;
use super::support::{FindBoxed, Hit};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const MEMBER_DECLARATION: &str = "memberDeclaration";
const MODIFIER: &str = "modifier";

/// What a reported member meets.
pub struct Criteria {
    /// The kind of the member's declaration, such as `fieldDeclaration`.
    pub declaration: String,
    /// Simple names of annotations, at least one of which the member has.
    pub annotations: BTreeSet<String>,
    /// Modifiers the member must have.
    pub modifiers: BTreeSet<String>,
    /// Modifiers the member must not have.
    pub absent_modifiers: BTreeSet<String>,
    /// Simple names of annotations the member must have none of.
    pub absent_annotations: BTreeSet<String>,
    /// A pattern found in the compact text of the declaration, none for any.
    pub text: Option<JavaRegex>,
}

/// The finder of the `annotated-member` check.
pub fn annotated_member(criteria: Criteria) -> FindBoxed {
    Box::new(move |root, _| {
        visits(root, &|kind| kind == MEMBER)
            .iter()
            .map(|visit| visit.node)
            .filter(|member| declares(member, &criteria.declaration) && meets(member, &criteria))
            .map(|member| Hit::at(member.span))
            .collect()
    })
}

fn declarations(member: &SyntaxNode) -> impl Iterator<Item = &SyntaxNode> {
    member
        .children
        .iter()
        .filter(|child| child.kind == MEMBER_DECLARATION)
}

fn declares(member: &SyntaxNode, kind: &str) -> bool {
    declarations(member)
        .flat_map(|declaration| declaration.children.iter())
        .any(|child| child.kind == kind)
}

fn meets(member: &SyntaxNode, criteria: &Criteria) -> bool {
    let keywords: BTreeSet<String> = member
        .children
        .iter()
        .filter(|child| child.kind == MODIFIER)
        .map(text)
        .filter(|written| !written.starts_with('@'))
        .collect();
    let annotations = annotations_of(member);
    let written: String = declarations(member).map(text).collect();
    !annotations.is_disjoint(&criteria.annotations)
        && annotations.is_disjoint(&criteria.absent_annotations)
        && criteria.text.as_ref().is_none_or(|re| re.is_match(&written))
        && criteria.modifiers.is_subset(&keywords)
        && keywords.is_disjoint(&criteria.absent_modifiers)
}
