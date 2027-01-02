//! The NullAway-style nullness rules, read from the annotations and syntax of a single file. They
//! run no flow analysis: a name that the method checks against null, tests with `instanceof`, or
//! assigns is never reported, and a declaration in another file is unknown, so the rules err
//! toward silence.
mod calls;
mod contracts;
mod flow;
mod generic_args;
mod generics;
mod init;
mod library;
mod lifecycle;
mod members;
mod annotation_placement;
mod empty_optional;
mod model;
mod null_kept;
mod optional_receivers;
mod private_guards;
mod regex_group;
mod override_pairs;
mod overrides;
pub mod plain;
mod set_up;
mod syntax;
mod tokens;
mod values;

pub(super) use values::{after_failure, holds};

use crate::domain::checks::finder_checks::{Hit, TypedHitFind};
use model::Type;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::rule::FactNeed;

const MARKED: &str = "org.jspecify.annotations.NullMarked";
const UNMARKED: &str = "org.jspecify.annotations.NullUnmarked";

/// The file as the finders read it.
struct Unit<'a> {
    pub root: &'a SyntaxNode,
    pub types: Vec<Type<'a>>,
    pub facts: &'a UnitTypeFacts,
}

type Finder = for<'a> fn(&Unit<'a>) -> Vec<Hit>;

/// The hit at `node`, with the text `{value}` stands for.
fn hit(node: &SyntaxNode, value: impl Into<String>) -> Hit {
    Hit::with(node.span, value)
}

const FINDERS: [(&str, Finder); 29] = [
    ("return-nullable", values::return_nullable),
    ("unbox-nullable", values::unbox_nullable),
    ("assign-field-nullable", values::assign_field),
    ("switch-expression-nullable", values::switch_expression),
    ("pass-nullable", calls::pass_nullable),
    ("dereference-nullable", calls::dereference_nullable),
    ("assign-nullable-to-nonnull-array", calls::nullable_to_array),
    ("cast-to-nonnull-arg-nonnull", calls::cast_to_nonnull),
    ("assign-generic-nullable", generics::assign_generic),
    ("pass-nullable-generic", generics::pass_generic),
    ("return-nullable-generic", generics::return_generic),
    ("wrong-override-return-generic", generics::override_return),
    ("wrong-override-param-generic", generics::override_param),
    ("type-parameter-cannot-be-nullable", generics::type_parameter),
    ("generic-inference-failure", generics::inference_failure),
    ("unrecognized-nullness-annotation-location", annotation_placement::annotation_location),
    ("field-no-init", init::field_no_init),
    ("method-no-init", init::method_no_init),
    ("nonnull-field-read-before-init", init::read_before_init),
    ("wrong-override-return", overrides::return_override),
    ("wrong-override-param", overrides::param_override),
    ("wrong-override-precondition", overrides::precondition),
    ("wrong-override-postcondition", overrides::postcondition),
    ("annotation-value-invalid", contracts::annotation_value_invalid),
    ("postcondition-not-satisfied", contracts::postcondition_not_satisfied),
    ("precondition-not-satisfied", contracts::precondition_not_satisfied),
    ("nullable-on-wrong-nested-class-level", annotation_placement::wrong_nested_level),
    ("nullable-varargs-unsupported", annotation_placement::varargs),
    ("get-on-empty-optional", empty_optional::get_on_empty_optional),
];

/// The names of the rules this module implements.
#[must_use]
pub fn names() -> Vec<&'static str> {
    FINDERS.iter().map(|(name, _)| *name).collect()
}

/// What the rule `name` reads: the type declarations and their annotations, and the calls for
/// `pass-nullable`, `dereference-nullable` and `return-nullable`.
#[must_use]
pub fn need(name: &str) -> FactNeed {
    if matches!(name, "pass-nullable" | "dereference-nullable" | "return-nullable") {
        FactNeed::of(
            &["classDeclaration", "interfaceDeclaration", "expression"],
            &[FactKind::Annotations, FactKind::Call],
        )
    } else if matches!(name, "field-no-init" | "method-no-init") {
        // The supertypes of a class tell which of its methods a framework calls.
        FactNeed::of(
            &["classDeclaration", "interfaceDeclaration"],
            &[FactKind::Annotations, FactKind::Members],
        )
    } else {
        FactNeed::of(
            &["classDeclaration", "interfaceDeclaration"],
            &[FactKind::Annotations],
        )
    }
}

/// The finder of the rule `name`, when it is one of [`names`].
#[must_use]
pub fn finder(name: &str) -> Option<TypedHitFind> {
    let (_, found) = FINDERS.iter().find(|(known, _)| *known == name)?;
    let found = *found;
    Some(Box::new(move |root, facts| {
        let unit = Unit {
            root,
            types: model::types(root, package_marked(root, facts)),
            facts,
        };
        found(&unit)
    }))
}

/// Reads the package default from the facts: the scopes of the file's first type.
fn package_marked(root: &SyntaxNode, facts: &UnitTypeFacts) -> bool {
    visits(root, &|kind| syntax::TYPES.contains(&kind))
        .first()
        .is_some_and(|visit| {
            let scopes = &facts.at(&visit.node.span).more.scopes;
            scopes.iter().any(|scope| scope == MARKED) && !scopes.iter().any(|scope| scope == UNMARKED)
        })
}

/// Runs `visit` for each method of each type that has a body.
fn methods(
    unit: &Unit<'_>,
    visit: &dyn Fn(&Type<'_>, &model::Method<'_>, &mut Vec<Hit>),
) -> Vec<Hit> {
    let mut hits = Vec::new();
    for ty in &unit.types {
        for method in &ty.methods {
            if method.body.is_some() {
                visit(ty, method, &mut hits);
            }
        }
    }
    hits
}

/// The written text of a node, for a `{value}`.
fn written(node: &SyntaxNode) -> String {
    text(node)
}
