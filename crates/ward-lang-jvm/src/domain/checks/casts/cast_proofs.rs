//! What proves the type of a cast operand: a test of the operand, of its class or of the class that
//! a caller names for it, and the type of the value that was written to it.
use crate::domain::checks::call_readers::call_arguments;
use crate::domain::checks::casts::cast_classes::{class_literal, class_receiver};
use crate::domain::checks::casts::held_types::{constants, last_written, writes};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::casts::known_conditions::{Known, bare, known_at, parts};
use crate::domain::checks::casts::returned_types::proven_result;
use crate::domain::checks::finder_checks::all_descendants;
use crate::domain::checks::type_compat::{EXPRESSION, receiver_of};
use crate::domain::checks::call_readers::invoked_name;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{TypeKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::check::text;

/// How many locals and calls lead from a class value back to the operand.
pub(super) const STEPS: usize = 8;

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

/// What is known where a cast is evaluated.
pub(super) struct Evidence<'a> {
    cast: &'a SyntaxNode,
    /// The nodes from the method to the cast.
    path: Vec<&'a SyntaxNode>,
    pub(super) to: &'a TypeRef,
    pub(super) types: &'a UnitTypeFacts,
    pub(super) constants: Vec<(String, &'a SyntaxNode)>,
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

    pub(super) fn method(&self) -> &'a SyntaxNode {
        self.path[0]
    }

    pub(super) fn is_operand(&self, expression: &SyntaxNode) -> bool {
        self.names.contains(&text(bare(expression)))
    }

    /// Whether the method tests one of `names` with `instanceof`, or its class.
    pub(super) fn tested(&self, names: &[String]) -> bool {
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
pub(super) fn equality(condition: &SyntaxNode, truth: bool) -> Option<(&SyntaxNode, &SyntaxNode, bool)> {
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
