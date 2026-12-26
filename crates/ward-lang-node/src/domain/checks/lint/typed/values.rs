//! The typed checks of single values: string conversions, enum comparisons, array deletes and
//! loops, negations, assertions, unbound methods and thrown values.

use super::conditions::conditions;
use super::{
    ARGUMENTS, EXPRESSION, SEQUENCE, TEMPLATE, TypedFind, ValueKind, first_argument, is_any,
    is_array, is_primitive, type_of, value_kind,
};
use crate::domain::checks::lint::text::{children_of, is_token, nodes_of, text_of};
use crate::domain::checks::type_text::split_outer;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Certainty, Span, SyntaxNode};
use ward_analysis_api::domain::types::{CallTarget, FactKind, TypeKind, TypeMembers, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

const TO_STRING: &str = "toString";

/// The parts of a call `callee(arguments)`, if `node` is one.
fn call_parts(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match node.children.as_slice() {
        [callee, arguments] if arguments.kind == ARGUMENTS => Some((callee, arguments)),
        _ => None,
    }
}

/// The parts of an infix node `left operator right`, if `node` has three parts.
fn infix(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode, &SyntaxNode)> {
    match node.children.as_slice() {
        [left, operator, right] => Some((left, operator, right)),
        _ => None,
    }
}

/// The operand of a prefix node `operator operand` whose operator is the token `token`.
fn prefixed<'a>(node: &'a SyntaxNode, token: &str) -> Option<&'a SyntaxNode> {
    match node.children.as_slice() {
        [operator, operand] if is_token(Some(operator), token) => Some(operand),
        _ => None,
    }
}

/// Reports an object converted to a string, in a template placeholder, by `String(value)` or by
/// `value.toString()`, when its type neither declares nor inherits its own `toString`, so it
/// prints as `[object Object]`.
#[derive(Debug, Clone)]
pub struct BaseToStringCheck {
    message: String,
}

impl BaseToStringCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The value that `String(value)` or `value.toString()` converts.
    fn converted(call: &SyntaxNode) -> Option<&SyntaxNode> {
        let (callee, arguments) = call_parts(call)?;
        if text_of(callee) == "String" {
            return first_argument(arguments);
        }
        let (object, dot, member) = infix(callee)?;
        (object.kind == EXPRESSION && is_token(Some(dot), ".") && text_of(member) == TO_STRING)
            .then_some(object)
    }
}

/// Whether `value` is an object whose members are known and have no `toString`.
fn is_base(types: &UnitTypeFacts, value: &SyntaxNode) -> bool {
    let has_to_string =
        |methods: &[CallTarget]| methods.iter().any(|method| method.name == TO_STRING);
    type_of(types, value).is_some_and(|ty| value_kind(ty) == ValueKind::Object)
        && types.members_of(&value.span).is_some_and(|members| {
            !has_to_string(&members.methods) && !has_to_string(&members.inherited_methods)
        })
}

impl TypedFind for BaseToStringCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Members]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let placeholders = nodes_of(root, TEMPLATE).into_iter().filter_map(|atom| {
            let (open, value, _) = infix(atom)?;
            is_token(Some(open), "${").then_some(value)
        });
        let conversions = nodes_of(root, EXPRESSION)
            .into_iter()
            .filter_map(Self::converted);
        placeholders
            .chain(conversions)
            .filter(|value| is_base(types, value))
            .map(|value| RuleMatch::at(value.span, self.message.clone()))
            .collect()
    }
}

/// Reports an equality between a value of an enum type and a value of a primitive type, which the
/// enum's members never equal in a type-safe way.
#[derive(Debug, Clone)]
pub struct EnumComparisonCheck {
    message: String,
}

impl EnumComparisonCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

fn is_enum(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    types
        .shape_of(&node.span)
        .is_some_and(|shape| shape.kind == TypeKind::Enum)
}

fn is_primitive_value(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    type_of(types, node).is_some_and(|ty| {
        matches!(
            value_kind(ty),
            ValueKind::Number | ValueKind::String | ValueKind::Boolean | ValueKind::Bigint
        )
    })
}

fn mixes_enum_and_primitive(types: &UnitTypeFacts, left: &SyntaxNode, right: &SyntaxNode) -> bool {
    (is_enum(types, left) && is_primitive_value(types, right))
        || (is_enum(types, right) && is_primitive_value(types, left))
}

impl TypedFind for EnumComparisonCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Shape]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| {
                infix(node).is_some_and(|(left, operator, right)| {
                    ["==", "!=", "===", "!=="].contains(&text_of(operator).as_str())
                        && mixes_enum_and_primitive(types, left, right)
                })
            })
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a `delete` of an element of an array, which leaves a hole instead of removing it.
#[derive(Debug, Clone)]
pub struct NoArrayDeleteCheck {
    message: String,
}

impl NoArrayDeleteCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn deletes_element(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
        let Some(target) = prefixed(node, "delete") else {
            return false;
        };
        match target.children.as_slice() {
            [object, index, ..] => {
                object.kind == EXPRESSION
                    && text_of(index).starts_with('[')
                    && type_of(types, object).is_some_and(is_array)
            }
            _ => false,
        }
    }
}

impl TypedFind for NoArrayDeleteCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| Self::deletes_element(types, node))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a `for ... in` loop over an array, whose indices are strings and not elements.
#[derive(Debug, Clone)]
pub struct NoForInArrayCheck {
    message: String,
}

impl NoForInArrayCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn loops_over_array(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
        let parts = &node.children;
        let Some(index) = parts.iter().position(|part| is_token(Some(part), "in")) else {
            return false;
        };
        parts
            .get(index + 1)
            .filter(|subject| subject.kind == SEQUENCE)
            .and_then(|subject| type_of(types, subject))
            .is_some_and(is_array)
    }
}

impl TypedFind for NoForInArrayCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, "iterationStatement")
            .into_iter()
            .filter(|node| Self::loops_over_array(types, node))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a unary minus whose operand is a known type that is neither a number, a bigint,
/// `never` nor `any`, which the minus cannot negate.
#[derive(Debug, Clone)]
pub struct UnaryMinusCheck {
    message: String,
}

impl UnaryMinusCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl TypedFind for UnaryMinusCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let unsafe_operand = |operand: &SyntaxNode| {
            type_of(types, operand).is_some_and(|ty| {
                !matches!(
                    value_kind(ty),
                    ValueKind::Any | ValueKind::Number | ValueKind::Bigint | ValueKind::Never
                )
            })
        };
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| prefixed(node, "-").is_some_and(unsafe_operand))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports an `as` assertion to the type the expression already has.
#[derive(Debug, Clone)]
pub struct UnnecessaryAssertionCheck {
    message: String,
}

impl UnnecessaryAssertionCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The spans of the assertions to `unknown` or `any` that are the value of another assertion, the
/// double assertion `x as unknown as T`: the middle step changes what the outer one may name.
fn double_assertion_steps(root: &SyntaxNode) -> BTreeSet<Span> {
    nodes_of(root, EXPRESSION)
        .into_iter()
        .filter_map(infix)
        .filter(|(_, operator, _)| is_token(Some(operator), "as"))
        .map(|(value, _, _)| value)
        .filter(|value| infix(value).is_some_and(|(_, _, ty)| matches!(text_of(ty).as_str(), "unknown" | "any")))
        .map(|value| value.span)
        .collect()
}

impl TypedFind for UnnecessaryAssertionCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let steps = double_assertion_steps(root);
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| !steps.contains(&node.span))
            .filter_map(|node| {
                let (value, _, ty) = infix(node).filter(|(_, operator, _)| is_token(Some(operator), "as"))?;
                let known = type_of(types, value)?;
                (known.display() == text_of(ty))
                    .then(|| RuleMatch::at(node.span, self.message.clone()).with_certainty(assertion_certainty(value, ty)))
            })
            .collect()
    }
}

/// How sure it is that an assertion to `target` changes nothing. A call or a `new` that the facts
/// type as `any` or `unknown` may only be a type the facts could not follow, such as an overload
/// whose parameters are unresolved, so the match is a loose one.
fn assertion_certainty(value: &SyntaxNode, target: &SyntaxNode) -> Certainty {
    let from_call = call_parts(value).is_some() || value.children.first().is_some_and(|first| is_token(Some(first), "new"));
    if from_call && matches!(text_of(target).as_str(), "any" | "unknown") { Certainty::Low } else { Certainty::High }
}

/// Reports a method read from an object without being called, such as `const f = obj.method`,
/// which loses the object as `this`. A property with the same name is not a method.
#[derive(Debug, Clone)]
pub struct UnboundMethodCheck {
    message: String,
}

impl UnboundMethodCheck {
    /// The check with the message of the rule.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The spans of the expressions whose method is used where it stays bound or is not read: called, with or
    /// without a cast around it, read to reach a member (`obj.method.bind(obj)`), or handed to
    /// `expect` to be asserted on.
    fn bound_uses(root: &SyntaxNode) -> BTreeSet<Span> {
        let mut uses = BTreeSet::new();
        // a test of the method (`if (x.m)`, `!x.m`, `x.m && ...`) does not take it away from its object;
        // the left of `||` is the value of the expression when it is truthy, so only a test around the
        // `||` binds it
        let kept_as_value = Self::or_operands(root);
        for (condition, _) in conditions(root) {
            if !kept_as_value.contains(&condition.span) {
                Self::bind_truthy(condition, &mut uses);
            }
        }
        for node in nodes_of(root, EXPRESSION) {
            if let Some((callee, arguments)) = call_parts(node) {
                Self::bind_through_wrappers(callee, &mut uses);
                if text_of(callee) == "expect" {
                    uses.extend(first_argument(arguments).map(|value| value.span));
                }
                if text_of(callee) == "Boolean"
                    && let Some(value) = first_argument(arguments)
                {
                    Self::bind_truthy(value, &mut uses);
                }
            }
            Self::bind_nullish_comparison(node, &mut uses);
            if let Some(operand) = prefixed(node, "typeof") {
                Self::bind_through_wrappers(operand, &mut uses);
            }
            // the target of an assignment is written, not read
            if let [target, operator, _] = node.children.as_slice()
                && is_token(Some(operator), "=")
            {
                uses.insert(target.span);
            }
            // `obj.method.bind(obj)`, and `obj.method!.call(obj)`, whose `!` is a part of its own
            if let [object, access @ .., _] = node.children.as_slice()
                && access.last().is_some_and(|access| is_token(Some(access), ".") || is_token(Some(access), "?."))
            {
                Self::bind_through_wrappers(object, &mut uses);
            }
        }
        uses
    }

    /// The spans of the left operands of `||`, which give their value to the expression.
    fn or_operands(root: &SyntaxNode) -> BTreeSet<Span> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter_map(infix)
            .filter(|(_, operator, _)| is_token(Some(operator), "||"))
            .map(|(left, _, _)| left.span)
            .collect()
    }

    /// Adds a value that is only tested for truthiness: the node, what it wraps, and the operands of
    /// the `&&`, `||` and `!` that it combines, whose values are only tested as well.
    fn bind_truthy(node: &SyntaxNode, uses: &mut BTreeSet<Span>) {
        Self::bind_through_wrappers(node, uses);
        let core = Self::unwrapped(node);
        if let Some(operand) = prefixed(core, "!") {
            Self::bind_truthy(operand, uses);
        }
        if let Some((left, operator, right)) = infix(core)
            && (is_token(Some(operator), "&&") || is_token(Some(operator), "||"))
        {
            Self::bind_truthy(left, uses);
            Self::bind_truthy(right, uses);
        }
    }

    /// Adds the operand of a comparison with `undefined` or `null`, which only tests it.
    fn bind_nullish_comparison(node: &SyntaxNode, uses: &mut BTreeSet<Span>) {
        let Some((left, operator, right)) = infix(node) else {
            return;
        };
        if !["===", "!==", "==", "!="].iter().any(|token| is_token(Some(operator), token)) {
            return;
        }
        let is_nullish = |side: &SyntaxNode| matches!(text_of(Self::unwrapped(side)).as_str(), "undefined" | "null");
        if is_nullish(right) {
            Self::bind_through_wrappers(left, uses);
        }
        if is_nullish(left) {
            Self::bind_through_wrappers(right, uses);
        }
    }

    /// The expression inside the parentheses, `as`, `satisfies` and `!` that wrap `node`.
    fn unwrapped(node: &SyntaxNode) -> &SyntaxNode {
        Self::wrapped(node).map_or(node, Self::unwrapped)
    }

    /// The node that `node` wraps in parentheses, `as`, `satisfies` or `!`, if it wraps one.
    fn wrapped(node: &SyntaxNode) -> Option<&SyntaxNode> {
        match node.children.as_slice() {
            [open, sequence, close]
                if is_token(Some(open), "(") && is_token(Some(close), ")") && sequence.children.len() == 1 =>
            {
                sequence.children.first()
            }
            [value, operator, _] if is_token(Some(operator), "as") || is_token(Some(operator), "satisfies") => Some(value),
            [value, bang] if is_token(Some(bang), "!") => Some(value),
            _ => None,
        }
    }

    /// Adds `node` and what it wraps in parentheses, `as` or `!` to `uses`.
    fn bind_through_wrappers(node: &SyntaxNode, uses: &mut BTreeSet<Span>) {
        uses.insert(node.span);
        if let Some(inner) = Self::wrapped(node) {
            Self::bind_through_wrappers(inner, uses);
        }
    }

    fn is_unbound(types: &UnitTypeFacts, node: &SyntaxNode, bound: &BTreeSet<Span>) -> bool {
        infix(node).is_some_and(|(object, dot, member)| {
            is_token(Some(dot), ".")
                && member.kind == "identifierName"
                && !bound.contains(&node.span)
                && is_method(types, object, &text_of(member))
        })
    }
}

/// Whether the name is a method of the object, and not one of its fields.
fn is_method(types: &UnitTypeFacts, object: &SyntaxNode, name: &str) -> bool {
    let Some(members) = types.members_of(&object.span) else {
        return false;
    };
    let has_method = |methods: &[CallTarget]| methods.iter().any(|method| method.name == name);
    let has_field = members
        .fields
        .iter()
        .chain(&members.inherited_fields)
        .any(|field| field.name == name);
    (has_method(&members.methods) || has_method(&members.inherited_methods)) && !has_field
}

impl TypedFind for UnboundMethodCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Members]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let bound = Self::bound_uses(root);
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| Self::is_unbound(types, node, &bound))
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports a `throw` of a value whose known type is not an error.
#[derive(Debug, Clone)]
pub struct OnlyThrowErrorCheck {
    allow_rethrowing: bool,
    allow_throwing_any: bool,
    allow_throwing_unknown: bool,
    allowed: BTreeSet<String>,
    message: String,
}

impl OnlyThrowErrorCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(
        allow_rethrowing: bool,
        allow_throwing_any: bool,
        allow_throwing_unknown: bool,
        allowed: BTreeSet<String>,
        message: String,
    ) -> Self {
        Self {
            allow_rethrowing,
            allow_throwing_any,
            allow_throwing_unknown,
            allowed,
            message,
        }
    }

    /// How sure it is that a thrown value of this type breaks the rule's options, or none when it
    /// does not. A class that is no `Error` by its own name may be one by its ancestors: a class
    /// whose ancestors the facts do not list is only a loose match.
    fn verdict(&self, ty: &TypeRef, members: Option<&TypeMembers>) -> Option<Certainty> {
        if self.allowed.contains(&ty.name) {
            return None;
        }
        if is_any(ty) {
            return (!self.allow_throwing_any).then_some(Certainty::High);
        }
        if ty.name == "unknown" && ty.array_depth == 0 {
            return (!self.allow_throwing_unknown).then_some(Certainty::High);
        }
        if throws_error(&ty.name) {
            return None;
        }
        if !is_class_reference(ty) {
            return Some(Certainty::High);
        }
        match members {
            Some(known) if known.ancestors.iter().any(|ancestor| is_error_name(&ancestor.name)) => None,
            Some(_) => Some(Certainty::High),
            None => Some(Certainty::Low),
        }
    }
}

/// Whether a type name is `Error` or a name that ends in it, such as `RangeError`.
fn is_error_name(name: &str) -> bool {
    name.ends_with("Error")
}

/// Whether every member of a type is an error, or an error with more members. `null` and
/// `undefined` do not count: the test of a property that drops them is not followed.
fn throws_error(name: &str) -> bool {
    let mut members = split_outer(name, '|').into_iter().filter(|member| !matches!(*member, "null" | "undefined")).peekable();
    members.peek().is_some() && members.all(|member| split_outer(member, '&').into_iter().any(is_error_name))
}

/// Whether the type is named by a class or interface identifier, and not a primitive, a literal or
/// an object type written out.
fn is_class_reference(ty: &TypeRef) -> bool {
    ty.array_depth == 0
        && !is_primitive(ty)
        && ty.name.chars().next().is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$')
        && ty.name.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.' | '<' | '>' | ',' | ' '))
}

/// The names of the catch parameters of the unit.
fn catch_parameters(root: &SyntaxNode) -> BTreeSet<String> {
    nodes_of(root, "catchProduction")
        .into_iter()
        .flat_map(|clause| children_of(clause, "identifier"))
        .map(text_of)
        .collect()
}

/// The two branches of a conditional expression, which may be wrapped in parentheses or a sequence.
fn conditional_branches(node: &SyntaxNode) -> Option<(&SyntaxNode, &SyntaxNode)> {
    match node.children.as_slice() {
        [only] if node.kind == SEQUENCE => conditional_branches(only),
        [open, inner, close] if is_token(Some(open), "(") && is_token(Some(close), ")") => conditional_branches(inner),
        [_, question, when_true, colon, when_false] if is_token(Some(question), "?") && is_token(Some(colon), ":") => {
            Some((when_true, when_false))
        }
        _ => None,
    }
}

/// The values a thrown expression can be: the branches of a conditional expression, through
/// parentheses and nested conditionals, or the expression itself.
fn thrown_values(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    match conditional_branches(node) {
        Some((when_true, when_false)) => {
            let mut values = thrown_values(when_true);
            values.extend(thrown_values(when_false));
            values
        }
        None => vec![node],
    }
}

/// The node of `value` that the facts type: the value, or the expression inside its parentheses.
fn typed_node<'a>(types: &UnitTypeFacts, value: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
    if type_of(types, value).is_some() {
        return Some(value);
    }
    match value.children.as_slice() {
        [open, inner, close] if is_token(Some(open), "(") && is_token(Some(close), ")") => typed_node(types, inner),
        [only] if value.kind == SEQUENCE => typed_node(types, only),
        _ => None,
    }
}

impl OnlyThrowErrorCheck {
    /// How sure it is that the thrown expression breaks the rule: the strongest verdict of its
    /// values, which are the branches of a conditional. A branch whose type the facts do not give is
    /// unknown and reports nothing; when no branch has a type, the type of the whole expression decides.
    fn thrown_verdict(&self, types: &UnitTypeFacts, thrown: &SyntaxNode) -> Option<Certainty> {
        let typed: Vec<&SyntaxNode> = thrown_values(thrown)
            .into_iter()
            .filter_map(|value| typed_node(types, value))
            .collect();
        let judged = if typed.is_empty() { typed_node(types, thrown).into_iter().collect() } else { typed };
        judged
            .into_iter()
            .filter_map(|node| self.verdict(type_of(types, node)?, types.members_of(&node.span)))
            .fold(None, |worst, next| match (worst, next) {
                (Some(Certainty::High), _) | (_, Certainty::High) => Some(Certainty::High),
                _ => Some(Certainty::Low),
            })
    }
}

impl TypedFind for OnlyThrowErrorCheck {
    fn kinds(&self) -> Vec<FactKind> {
        vec![FactKind::Type, FactKind::Members]
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let catch_names = catch_parameters(root);
        nodes_of(root, "throwStatement")
            .into_iter()
            .flat_map(|statement| children_of(statement, SEQUENCE))
            .filter(|thrown| !(self.allow_rethrowing && catch_names.contains(&text_of(thrown))))
            .filter_map(|thrown| {
                let certainty = self.thrown_verdict(types, thrown)?;
                Some(RuleMatch::at(thrown.span, self.message.clone()).with_certainty(certainty))
            })
            .collect()
    }
}
