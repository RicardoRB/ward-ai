//! What a `Class` value says about the operand of a cast: where the class comes from, and which
//! type the operand has when the class is a known one.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::casts::cast_proofs::{Evidence, STEPS, equality};
use crate::domain::checks::casts::held_types::{PRIMITIVES, boxes_to, holds, is_a, same, writes};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::casts::known_conditions::{Known, bare};
use crate::domain::checks::finder_checks::all_descendants;
use crate::domain::checks::call_readers::invoked_name;
use crate::domain::checks::type_compat::{only_component, receiver_of};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

const CLASS: &str = "java.lang.Class";
const OBJECT: &str = "java.lang.Object";

/// How a class value relates to the operand of the cast.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Origin {
    /// `operand.getClass()`.
    Class,
    /// The component type of an array operand.
    Component,
    /// A `Class` parameter: the caller names the class or the component type.
    Given,
    /// A class that a call computes from one of the others, such as the primitive of a box.
    Derived,
}

impl<'a> Evidence<'a> {
    /// `kind == Sub.class`.
    pub(super) fn is_class(&self, kind: &SyntaxNode, literal: &SyntaxNode) -> bool {
        let Some(origin) = self.origin(kind, STEPS) else {
            return false;
        };
        named_class(literal, self.types).is_some_and(|class| self.fits(&class, origin))
            || origin != Origin::Component && self.to.array_depth == 0 && self.names_subtype(literal)
    }

    /// Whether a value whose class, or component type, is `class` has the cast type.
    pub(super) fn fits(&self, class: &TypeRef, origin: Origin) -> bool {
        let deeper = |by: usize| TypeRef { array_depth: class.array_depth + by, ..class.clone() };
        let (whole, element) = match origin {
            Origin::Class => (true, false),
            Origin::Component => (false, true),
            Origin::Given | Origin::Derived => (true, true),
        };
        let boxed = |ty: &TypeRef| ty.array_depth == self.to.array_depth && boxes_to(ty, self.to);
        let value = deeper(0);
        let array = deeper(1);
        whole && (same(&value, self.to) || value.array_depth == 0 && boxed(&value))
            || element && (same(&array, self.to) || origin == Origin::Derived && boxed(&array))
    }

    /// Where a `Class` value comes from, none when it is not known to describe the operand.
    pub(super) fn origin(&self, kind: &SyntaxNode, steps: usize) -> Option<Origin> {
        let kind = bare(kind);
        let steps = steps.checked_sub(1)?;
        if kind.children.iter().any(|part| part.kind == "methodCall") {
            return self.computed(kind, steps);
        }
        let name = text(kind);
        if let Some((_, value)) = self.constants.iter().find(|(constant, _)| *constant == name) {
            return self.origin(value, steps);
        }
        (self.is_class_value(kind) && is_parameter(self.method(), &name) && !writes(self.method(), &name))
            .then_some(Origin::Given)
    }

    pub(super) fn computed(&self, call: &SyntaxNode, steps: usize) -> Option<Origin> {
        let arguments = call_arguments(call);
        if let (Some(receiver), true) = (receiver_of(call), arguments.is_empty()) {
            return match invoked_name(call).as_str() {
                "getClass" => self.is_operand(receiver).then_some(Origin::Class),
                "getComponentType" | "componentType" => self.origin(receiver, steps).map(|_| Origin::Component),
                _ => None,
            };
        }
        (self.is_class_value(call) && arguments.iter().any(|argument| self.origin(argument, steps).is_some()))
            .then_some(Origin::Derived)
    }

    pub(super) fn is_class_value(&self, expression: &SyntaxNode) -> bool {
        self.types.type_of(&expression.span).is_some_and(|ty| ty.name == CLASS && ty.array_depth == 0)
    }

    /// `operand.getClass() == other.getClass()` where `other` is a value of the cast type, or is tested.
    pub(super) fn shares_class(&self, one: &SyntaxNode, other: &SyntaxNode) -> bool {
        let (Some(mine), Some(theirs)) = (class_receiver(one), class_receiver(other)) else {
            return false;
        };
        self.is_operand(mine) && (holds(theirs, self.to, self.types) || self.tested(&[text(theirs)]))
    }

    /// Whether `class` names the cast type or a subtype; a literal of a class that is not resolved counts.
    pub(super) fn names_subtype(&self, class: &SyntaxNode) -> bool {
        if let Some(element) = only_component(class, self.types) {
            return element.ty.as_ref().is_some_and(|ty| is_a(ty, element.members.as_ref(), self.to));
        }
        class_literal(class).is_some() && named_class(class, self.types).is_none_or(|ty| same(&ty, self.to))
    }

    /// Whether the component type was compared with every primitive class and is none of them, so
    /// the array is an `Object[]`.
    pub(super) fn no_primitive_left(&self, known: &[Known<'a>]) -> bool {
        let excluded: BTreeSet<String> = known
            .iter()
            .filter_map(|(condition, truth)| equality(condition, !truth))
            .filter(|(_, _, equal)| *equal)
            .flat_map(|(left, right, _)| [(left, right), (right, left)])
            .filter(|(kind, _)| matches!(self.origin(kind, STEPS), Some(Origin::Component | Origin::Given)))
            .filter_map(|(_, literal)| named_class(literal, self.types))
            .filter(|class| class.primitive && class.array_depth == 0)
            .map(|class| class.name)
            .collect();
        self.to.name == OBJECT
            && self.to.array_depth == 1
            && PRIMITIVES.iter().all(|(primitive, _)| excluded.contains(*primitive))
    }
}

/// `x` of `x.getClass()`.
pub(super) fn class_receiver(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let call = bare(expression);
    receiver_of(call).filter(|_| invoked_name(call) == "getClass" && call_arguments(call).is_empty())
}

/// The type written in a class literal.
pub(super) fn class_literal(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let primary = kid(bare(expression), "primary")?;
    kid(primary, "'class'")?;
    kid(primary, "typeTypeOrVoid")
}

/// The type that `long.class`, `Sub.class` or `Long.TYPE` names; none for any other expression and
/// for a type that is not resolved.
pub(super) fn named_class(expression: &SyntaxNode, types: &UnitTypeFacts) -> Option<TypeRef> {
    if let Some(written) = class_literal(expression) {
        return kid(written, "typeType").and_then(|ty| types.type_of(&ty.span)).cloned();
    }
    let field = bare(expression);
    let class = types.type_of(&field.span).filter(|ty| ty.name == CLASS)?;
    let named = kids(field, "identifier").last().is_some_and(|name| text(name) == "TYPE");
    let boxed = class.arguments.first().filter(|_| named)?;
    let (primitive, _) = PRIMITIVES.iter().find(|(_, whole)| *whole == boxed.name)?;
    TypeRef::of(*primitive).ok().map(|ty| TypeRef { primitive: true, ..ty })
}

pub(super) fn is_parameter(method: &SyntaxNode, name: &str) -> bool {
    kid(method, "formalParameters").is_some_and(|list| {
        all_descendants(list).into_iter().any(|node| node.kind == "variableDeclaratorId" && text(node) == name)
    })
}
