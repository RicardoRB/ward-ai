//! What proves the type of a cast operand: a test of the operand, of its class or of the class that
//! a caller names for it, and the type of the value that was written to it.
use super::call_match::call_arguments;
use super::held_types::{PRIMITIVES, boxes_to, constants, holds, is_a, last_written, same, writes};
use super::jnodes::{kid, kids};
use super::known_conditions::{Known, bare, known_at, parts};
use super::returned_types::proven_result;
use super::support::all_descendants;
use super::type_compat::{EXPRESSION, invoked_name, only_argument, only_component, receiver_of};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

const CLASS: &str = "java.lang.Class";
const COLLECTION: &str = "java.util.Collection";
const MAP: &str = "java.util.Map";
const OBJECT: &str = "java.lang.Object";
/// How many locals and calls lead from a class value back to the operand.
const STEPS: usize = 8;

/// Whether the code around `cast` proves that its operand is of the cast type, or tests it.
pub(super) fn proven(cast: &SyntaxNode, ancestors: &[&SyntaxNode], types: &UnitTypeFacts) -> bool {
    let Some(to) = types.type_of(&cast.span) else {
        return false;
    };
    let operand = &cast.children[3];
    if proven_result(operand, ancestors, to, types) {
        return true;
    }
    let method = ancestors
        .iter()
        .rposition(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration"));
    let Some(start) = method else {
        return false;
    };
    let mut path = ancestors[start..].to_vec();
    path.push(cast);
    let evidence = Evidence::new(cast, path, to, types);
    evidence.tested(&evidence.names)
        || evidence.known()
        || evidence.failure_caught()
        || last_written(&evidence.path, &evidence.names[0], to, types)
}

/// How a class value relates to the operand of the cast.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    /// `operand.getClass()`.
    Class,
    /// The component type of an array operand.
    Component,
    /// A `Class` parameter: the caller names the class or the component type.
    Given,
    /// A class that a call computes from one of the others, such as the primitive of a box.
    Derived,
}

/// What is known where a cast is evaluated.
struct Evidence<'a> {
    cast: &'a SyntaxNode,
    /// The nodes from the method to the cast.
    path: Vec<&'a SyntaxNode>,
    to: &'a TypeRef,
    types: &'a UnitTypeFacts,
    constants: Vec<(String, &'a SyntaxNode)>,
    /// The operand, then the locals that hold the same value.
    names: Vec<String>,
}

impl<'a> Evidence<'a> {
    fn new(cast: &'a SyntaxNode, path: Vec<&'a SyntaxNode>, to: &'a TypeRef, types: &'a UnitTypeFacts) -> Self {
        let constants = constants(path[0]);
        let operand = text(&cast.children[3]);
        let mut names = vec![operand.clone()];
        if !writes(path[0], &operand) {
            names.extend(constants.iter().filter(|(_, value)| copies(value, &operand)).map(|(name, _)| name.clone()));
        }
        Self { cast, path, to, types, constants, names }
    }

    fn method(&self) -> &'a SyntaxNode {
        self.path[0]
    }

    fn is_operand(&self, expression: &SyntaxNode) -> bool {
        self.names.contains(&text(bare(expression)))
    }

    /// Whether the method tests one of `names` with `instanceof`, or its class.
    fn tested(&self, names: &[String]) -> bool {
        all_descendants(self.method()).into_iter().any(|node| {
            matches!(parts(node).as_slice(), [value, test, ..] if test.kind == "'instanceof'" && names.contains(&text(value)))
                || compares_class(node, names)
        })
    }

    /// Whether a condition that holds at the cast proves the type.
    fn known(&self) -> bool {
        let known: Vec<Known<'a>> = known_at(&self.path)
            .into_iter()
            .filter(|(condition, _)| !self.changed_since(condition))
            .collect();
        known.iter().any(|(condition, truth)| self.proves(condition, *truth)) || self.no_primitive_left(&known)
    }

    /// Whether the operand is written between `condition` and the cast.
    fn changed_since(&self, condition: &SyntaxNode) -> bool {
        all_descendants(self.method())
            .into_iter()
            .filter(|node| node.span.start_offset() >= condition.span.end_offset())
            .filter(|node| node.span.end_offset() <= self.cast.span.start_offset())
            .any(|node| super::held_types::assigned(node, &self.names[0]).is_some())
    }

    fn proves(&self, condition: &SyntaxNode, truth: bool) -> bool {
        if let Some((left, right, true)) = equality(condition, truth) {
            return self.is_tag(left, right)
                || self.is_tag(right, left)
                || self.is_class(left, right)
                || self.is_class(right, left)
                || self.shares_class(left, right)
                || self.shares_class(right, left);
        }
        truth && (self.is_element(condition) || self.is_instance(condition) || self.is_asserted(condition))
    }

    /// `operand.kind == Kind.SUB` or `operand.kind() == Kind.SUB`, an enum constant with the name of the cast type.
    fn is_tag(&self, tag: &SyntaxNode, constant: &SyntaxNode) -> bool {
        let plain = |written: &str| written.rsplit('.').next().unwrap_or_default().replace('_', "").to_lowercase();
        matches!(parts(bare(tag)).as_slice(), [holder, dot, _] if dot.kind == "'.'" && self.is_operand(holder))
            && self.types.shape_of(&constant.span).is_some_and(|shape| shape.kind == TypeKind::Enum)
            && plain(&text(constant)) == plain(&self.to.name)
    }

    /// Whether the cast stands in a `try` block that catches `ClassCastException`.
    fn failure_caught(&self) -> bool {
        self.path.windows(2).any(|pair| {
            pair[1].kind == "block"
                && kids(pair[0], "catchClause")
                    .into_iter()
                    .filter_map(|clause| kid(clause, "catchType"))
                    .any(|caught| text(caught).split('|').any(|ty| ty.rsplit('.').next() == Some("ClassCastException")))
        })
    }

    /// `kind == Sub.class`.
    fn is_class(&self, kind: &SyntaxNode, literal: &SyntaxNode) -> bool {
        let Some(origin) = self.origin(kind, STEPS) else {
            return false;
        };
        named_class(literal, self.types).is_some_and(|class| self.fits(&class, origin))
            || origin != Origin::Component && self.to.array_depth == 0 && self.names_subtype(literal)
    }

    /// Whether a value whose class, or component type, is `class` has the cast type.
    fn fits(&self, class: &TypeRef, origin: Origin) -> bool {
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
    fn origin(&self, kind: &SyntaxNode, steps: usize) -> Option<Origin> {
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

    fn computed(&self, call: &SyntaxNode, steps: usize) -> Option<Origin> {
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

    fn is_class_value(&self, expression: &SyntaxNode) -> bool {
        self.types.type_of(&expression.span).is_some_and(|ty| ty.name == CLASS && ty.array_depth == 0)
    }

    /// `operand.getClass() == other.getClass()` where `other` is a value of the cast type, or is tested.
    fn shares_class(&self, one: &SyntaxNode, other: &SyntaxNode) -> bool {
        let (Some(mine), Some(theirs)) = (class_receiver(one), class_receiver(other)) else {
            return false;
        };
        self.is_operand(mine) && (holds(theirs, self.to, self.types) || self.tested(&[text(theirs)]))
    }

    /// `collection.contains(operand)` where the elements are values of the cast type, and the same
    /// for the keys and the values of a map.
    fn is_element(&self, call: &SyntaxNode) -> bool {
        let (at, holder) = match invoked_name(call).as_str() {
            "contains" => (0, COLLECTION),
            "containsKey" => (0, MAP),
            "containsValue" => (1, MAP),
            _ => return false,
        };
        let (Some(receiver), Some(argument)) = (receiver_of(call), only_argument(call)) else {
            return false;
        };
        let Some(members) = self.types.members_of(&receiver.span) else {
            return false;
        };
        let holds_elements = self.types.type_of(&receiver.span).is_some_and(|ty| ty.name == holder)
            || members.ancestors.iter().any(|above| above.name == holder);
        self.is_operand(argument)
            && holds_elements
            && members.components.get(at).is_some_and(|element| {
                element.ty.as_ref().is_some_and(|ty| is_a(ty, element.members.as_ref(), self.to))
            })
    }

    /// `Sub.class.isInstance(operand)`, `Sub.class.isAssignableFrom(operand.getClass())` and
    /// `kind.isAnnotation()`, `isEnum()` or `isRecord()`.
    fn is_instance(&self, call: &SyntaxNode) -> bool {
        let Some(receiver) = receiver_of(call) else {
            return false;
        };
        let argument = only_argument(call);
        let family = match invoked_name(call).as_str() {
            "isInstance" => return argument.is_some_and(|a| self.is_operand(a)) && self.names_subtype(receiver),
            "isAssignableFrom" => {
                let origin = argument.and_then(|a| self.origin(a, STEPS));
                return matches!(origin, Some(Origin::Class | Origin::Given)) && self.names_subtype(receiver);
            }
            "isAnnotation" => "java.lang.annotation.Annotation",
            "isEnum" => "java.lang.Enum",
            "isRecord" => "java.lang.Record",
            _ => return false,
        };
        let origin = self.origin(receiver, STEPS);
        let class = TypeRef::of(family).ok();
        origin.zip(class).is_some_and(|(origin, class)| origin != Origin::Derived && self.fits(&class, origin))
    }

    /// `assertInstanceOf(Sub.class, operand)` and `assertThat(operand).isInstanceOf(Sub.class)`.
    fn is_asserted(&self, call: &SyntaxNode) -> bool {
        let arguments = call_arguments(call);
        match (invoked_name(call).as_str(), arguments.as_slice()) {
            ("assertInstanceOf", [class, value, ..]) => self.is_operand(value) && self.names_subtype(class),
            ("isInstanceOf" | "isExactlyInstanceOf", [class]) => {
                receiver_of(call).is_some_and(|subject| self.is_subject(subject)) && self.names_subtype(class)
            }
            // The rest of a chain of assertions: `assertThat(o).isInstanceOf(Sub.class).isNotNull()`.
            _ => receiver_of(call).is_some_and(|before| self.is_asserted(before)),
        }
    }

    /// `assertThat(operand)`, also after assertions that keep their subject.
    fn is_subject(&self, call: &SyntaxNode) -> bool {
        match invoked_name(call).as_str() {
            "assertThat" => only_argument(call).is_some_and(|value| self.is_operand(value)),
            "isNotNull" | "as" | "describedAs" => receiver_of(call).is_some_and(|before| self.is_subject(before)),
            _ => false,
        }
    }

    /// Whether `class` names the cast type or a subtype; a literal of a class that is not resolved counts.
    fn names_subtype(&self, class: &SyntaxNode) -> bool {
        if let Some(element) = only_component(class, self.types) {
            return element.ty.as_ref().is_some_and(|ty| is_a(ty, element.members.as_ref(), self.to));
        }
        class_literal(class).is_some() && named_class(class, self.types).is_none_or(|ty| same(&ty, self.to))
    }

    /// Whether the component type was compared with every primitive class and is none of them, so
    /// the array is an `Object[]`.
    fn no_primitive_left(&self, known: &[Known<'a>]) -> bool {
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

/// Whether `value` is `operand`, or `operand != null ? operand : other`.
fn copies(value: &SyntaxNode, operand: &str) -> bool {
    match parts(bare(value)).as_slice() {
        [condition, question, whole, _, _] if text(question) == "?" => {
            text(bare(whole)) == operand
                && matches!(parts(bare(condition)).as_slice(), [tested, operator, null]
                    if operator.kind == "'!='" && text(tested) == operand && text(null) == "null")
        }
        _ => text(bare(value)) == operand,
    }
}

/// `getClass() != operand.getClass()` or `.equals` of the two, in either order: the operand's class
/// is compared with `getClass()` or a class literal.
fn compares_class(node: &SyntaxNode, names: &[String]) -> bool {
    let own = |side: &SyntaxNode| {
        matches!(text(side).as_str(), "getClass()" | "this.getClass()") || class_literal(side).is_some()
    };
    let tested = |side: &SyntaxNode| class_receiver(side).is_some_and(|receiver| names.contains(&text(receiver)));
    node.kind == EXPRESSION
        && equality(node, true)
            .is_some_and(|(left, right, _)| tested(left) && own(right) || tested(right) && own(left))
}

/// The sides of `a == b`, `a != b`, `a.equals(b)` or `Objects.equals(a, b)`, and whether they are
/// equal when the condition is `truth`.
fn equality(condition: &SyntaxNode, truth: bool) -> Option<(&SyntaxNode, &SyntaxNode, bool)> {
    match parts(condition).as_slice() {
        [left, operator, right] if matches!(operator.kind.as_str(), "'=='" | "'!='") => {
            Some((*left, *right, truth == (operator.kind == "'=='")))
        }
        _ if invoked_name(condition) == "equals" => match call_arguments(condition).as_slice() {
            [other] => receiver_of(condition).map(|receiver| (receiver, *other, truth)),
            [left, right] => Some((*left, *right, truth)),
            _ => None,
        },
        _ => None,
    }
}

/// `x` of `x.getClass()`.
fn class_receiver(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    let call = bare(expression);
    receiver_of(call).filter(|_| invoked_name(call) == "getClass" && call_arguments(call).is_empty())
}

/// The type written in a class literal.
fn class_literal(expression: &SyntaxNode) -> Option<&SyntaxNode> {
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

fn is_parameter(method: &SyntaxNode, name: &str) -> bool {
    kid(method, "formalParameters").is_some_and(|list| {
        all_descendants(list).into_iter().any(|node| node.kind == "variableDeclaratorId" && text(node) == name)
    })
}
