//! An override whose explicit nullness annotations break the contract of the method it overrides:
//! a parameter made non-null where the overridden one is nullable, or a return value made nullable
//! where the overridden one is non-null. An overridden method that is unknown, or that has no
//! explicit annotation, is never reported.
use crate::domain::checks::finder_checks::TypedFind;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{Visit, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const METHOD: &str = "methodDeclaration";

/// What the check looks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A parameter annotated non-null that the overridden method declares nullable.
    ParameterTightens,
    /// A return value annotated nullable that the overridden method declares non-null.
    ReturnRelaxes,
}

impl Mode {
    /// The mode a rule's `mode` names, with `-` or `_` and any case.
    #[must_use]
    pub fn named(mode: &str) -> Option<Self> {
        match mode.replace('-', "_").to_lowercase().as_str() {
            "parameter_tightens" => Some(Self::ParameterTightens),
            "return_relaxes" => Some(Self::ReturnRelaxes),
            _ => None,
        }
    }
}

/// What the check reads: the methods, their overrides and annotations.
#[must_use]
pub fn need() -> FactNeed {
    FactNeed::of(&[METHOD], &[FactKind::Overrides, FactKind::Annotations])
}

/// The finder of an override-nullness check; `nullable` and `non_null` are the qualified names of
/// the annotations that make a value nullable or non-null.
pub fn finder(mode: Mode, nullable: BTreeSet<String>, non_null: BTreeSet<String>) -> TypedFind {
    Box::new(move |root, types| {
        visits(root, &|kind| kind == METHOD)
            .iter()
            .filter(|visit| broken(mode, visit, types, &nullable, &non_null))
            .map(|visit| visit.node.span)
            .collect::<Vec<Span>>()
    })
}

fn broken(
    mode: Mode,
    visit: &Visit<'_>,
    types: &UnitTypeFacts,
    nullable: &BTreeSet<String>,
    non_null: &BTreeSet<String>,
) -> bool {
    let facts = types.at(&visit.node.span);
    match mode {
        Mode::ReturnRelaxes => {
            facts.annotations.iter().any(|note| nullable.contains(note))
                && facts.more.overrides.iter().any(|target| {
                    target.annotations.iter().any(|note| non_null.contains(note))
                })
        }
        Mode::ParameterTightens => tightens(visit.node, &facts.more.overrides, nullable, non_null),
    }
}

fn tightens(
    method: &SyntaxNode,
    overridden: &[CallTarget],
    nullable: &BTreeSet<String>,
    non_null: &BTreeSet<String>,
) -> bool {
    let parameters: Vec<&SyntaxNode> = visits(method, &|kind| kind == "formalParameter")
        .iter()
        .map(|visit| visit.node)
        .collect();
    overridden.iter().any(|target| {
        parameters
            .iter()
            .zip(&target.parameter_annotations)
            .any(|(parameter, inherited)| {
                is_non_null(parameter, non_null)
                    && inherited.iter().any(|note| nullable.contains(note))
            })
    })
}

/// Whether the parameter itself is annotated non-null; an annotation of a type argument says
/// nothing of it.
fn is_non_null(parameter: &SyntaxNode, non_null: &BTreeSet<String>) -> bool {
    let annotations = visits(parameter, &|kind| kind == "annotation");
    let mut own = annotations.iter().filter(|visit| visit.ancestors.iter().all(|above| above.kind != "typeArguments"));
    own.any(|visit| {
        let name = crate::domain::checks::nullness::null_flow::syntax::simple_name(visit.node);
        non_null.iter().any(|full| full.ends_with(&format!(".{name}")))
    })
}
