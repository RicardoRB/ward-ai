//! A member of a class body that has one of the given annotations, all of the required modifiers
//! and none of the forbidden ones. Annotations are matched by simple name; a forbidden one also
//! counts where only a type-use annotation can be written, in the type a method returns.
use crate::domain::checks::jsyntax::{annotations_of, simple_annotation};
use crate::domain::checks::members::MEMBER;
use crate::domain::checks::finder_checks::{FindBoxed, Hit};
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
        && return_type_annotations(member).is_disjoint(&criteria.absent_annotations)
        && criteria.text.as_ref().is_none_or(|re| re.is_match(&written))
        && criteria.modifiers.is_subset(&keywords)
        && keywords.is_disjoint(&criteria.absent_modifiers)
}

/// The annotations on the outermost type a method returns: `byte @A []` and `java.lang.@A Object`,
/// not those on an element type or a type argument.
fn return_type_annotations(member: &SyntaxNode) -> BTreeSet<String> {
    let returned = declarations(member)
        .flat_map(|declaration| declaration.children.iter())
        .flat_map(|method| method.children.iter())
        .filter(|child| child.kind == "typeTypeOrVoid")
        .flat_map(|child| child.children.iter())
        .find(|child| child.kind == "typeType");
    let Some(returned) = returned else {
        return BTreeSet::new();
    };
    let parts = &returned.children;
    let on_type: Vec<&SyntaxNode> = match parts.iter().position(|part| part.kind == "'['") {
        // Only the annotations right before the first `[` belong to the array itself.
        Some(dimension) => parts[..dimension]
            .iter()
            .rev()
            .take_while(|part| part.kind == "annotation")
            .collect(),
        None => parts
            .iter()
            .chain(
                parts
                    .iter()
                    .filter(|part| part.kind == "classOrInterfaceType")
                    .flat_map(|part| part.children.iter())
                    .flat_map(|class| class.children.iter()),
            )
            .filter(|part| part.kind == "annotation")
            .collect(),
    };
    on_type
        .into_iter()
        .map(|annotation| simple_annotation(&text(annotation)))
        .collect()
}
