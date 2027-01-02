//! Typed checks on operands and arguments: binary operators, typed calls and call arguments.
use crate::domain::checks::calls::call_match::call_arguments;
use crate::domain::checks::finder_checks::{TypedFind, descendants};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{CallTarget, ConstantValue, FactKind, UnitTypeFacts};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::FactNeed;

const EXPRESSION: &str = "expression";
const METHOD_CALL: &str = "methodCall";
const OPERANDS: usize = 3;
const CAST_PARTS: usize = 4;
const HEX: u32 = 16;
const DECIMAL: u32 = 10;
const OCTAL: u32 = 8;
const BINARY: u32 = 2;
const INT_BITS: u32 = 32;
const LONG_BITS: u32 = 64;
const PAIR: usize = 2;

/// What the operand and typed-call checks read.
#[must_use]
pub fn type_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type])
}

/// What `call-arguments` reads.
#[must_use]
pub fn arguments_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Call, FactKind::Type])
}

/// The allowed right literals of a left operand type.
#[derive(Debug, Clone, Copy, Default)]
pub struct Range {
    /// The smallest allowed literal.
    pub min: Option<i128>,
    /// The largest allowed literal.
    pub max: Option<i128>,
}

impl Range {
    const fn limits(self) -> bool {
        self.min.is_some() || self.max.is_some()
    }

    fn excludes(self, value: i128) -> bool {
        self.min.is_some_and(|low| value < low) || self.max.is_some_and(|high| value > high)
    }
}

/// What `binary-operand-type` reads: the operand types and the constants of its operands.
#[must_use]
pub fn binary_need() -> FactNeed {
    FactNeed::of(&[EXPRESSION], &[FactKind::Type, FactKind::Constant])
}

/// What `binary-operand-type` reports.
pub struct BinaryRule {
    /// The operators of the expressions to read.
    pub operators: BTreeSet<String>,
    /// The left operand types, each with the literals allowed on the right.
    pub types: BTreeMap<String, Range>,
    /// Whether the right operand must have one of the types as well.
    pub both: bool,
    /// Whether a type that either operand has counts, not only the left one.
    pub either_operand: bool,
    /// The expressions that are left out.
    pub skips: Skips,
}

/// The expressions `binary-operand-type` leaves out.
#[derive(Clone, Copy)]
pub struct Skips {
    /// An expression whose two operands are constants that are not negative.
    pub non_negative_constants: bool,
    /// An expression that a cast to one of the types narrows.
    pub narrowing_cast: bool,
}

/// Reports `left op right` when the left type is listed and the right literal is out of range.
pub fn binary_operand_type(rule: BinaryRule) -> TypedFind {
    Box::new(move |root, facts| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter(|visit| reported(visit.node, &rule, facts))
            .filter(|visit| !(rule.skips.narrowing_cast && narrowed(&visit.ancestors, &rule)))
            .map(|visit| visit.node.span)
            .collect()
    })
}

/// Whether a cast to one of the rule's types, with only parentheses between, holds the expression:
/// the cast drops the upper bits that sign extension would change.
fn narrowed(ancestors: &[&SyntaxNode], rule: &BinaryRule) -> bool {
    ancestors
        .iter()
        .rev()
        .find(|node| !parenthesized(node))
        .is_some_and(|node| {
            let parts = &node.children;
            parts.len() == CAST_PARTS
                && text(&parts[0]) == "("
                && parts[1].kind == "typeType"
                && rule.types.contains_key(&text(&parts[1]))
        })
}

/// A parenthesized expression is an `expression` of one `primary` of `(`, an expression and `)`.
fn parenthesized(node: &SyntaxNode) -> bool {
    let parts = &node.children;
    match node.kind.as_str() {
        "primary" => {
            parts.len() == OPERANDS && text(&parts[0]) == "(" && text(&parts[2]) == ")"
        }
        EXPRESSION => parts.len() == 1 && parts[0].kind == "primary",
        _ => false,
    }
}

fn reported(node: &SyntaxNode, rule: &BinaryRule, facts: &UnitTypeFacts) -> bool {
    let parts = &node.children;
    let (Some(left), Some(right)) = (parts.first(), parts.last()) else {
        return false;
    };
    if parts.len() < OPERANDS || left.kind != EXPRESSION || right.kind != EXPRESSION {
        return false;
    }
    let operator: String = parts[1..parts.len() - 1].iter().map(text).collect();
    let range = facts
        .type_of(&left.span)
        .and_then(|ty| rule.types.get(&ty.name))
        .or_else(|| {
            rule.either_operand
                .then(|| facts.type_of(&right.span))
                .flatten()
                .and_then(|ty| rule.types.get(&ty.name))
        });
    rule.operators.contains(&operator)
        && range.is_some_and(|range| {
            (!rule.both
                || facts
                .type_of(&right.span)
                .is_some_and(|ty| rule.types.contains_key(&ty.name)))
                && outside_range(right, *range)
        })
        && !(rule.skips.non_negative_constants
            && non_negative(left, facts)
            && non_negative(right, facts))
}

fn non_negative(operand: &SyntaxNode, facts: &UnitTypeFacts) -> bool {
    let known = match facts.constant(&operand.span) {
        Some(ConstantValue::Long(value)) => Some(i128::from(*value)),
        _ => None,
    };
    known
        .or_else(|| parse_literal(&text(operand).replace('_', "")))
        .is_some_and(|value| value >= 0)
}

fn outside_range(right: &SyntaxNode, range: Range) -> bool {
    if !range.limits() {
        return true;
    }
    parse_literal(&text(right).replace('_', "")).is_some_and(|value| range.excludes(value))
}

/// The value of an integer literal, with its sign, by the rules of the language: a literal with a
/// radix prefix or a leading zero that has no `L` is an `int`, so one with the high bit set is
/// negative.
fn parse_literal(written: &str) -> Option<i128> {
    let (negative, body) = written
        .strip_prefix('-')
        .map_or((false, written), |rest| (true, rest));
    let suffixed = body.ends_with(['L', 'l']);
    let digits = body.strip_suffix(['L', 'l']).unwrap_or(body);
    let radix = radix_of(digits);
    let number = &digits[prefix_length(radix)..];
    if number.is_empty() || !number.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    let magnitude = i128::from_str_radix(number, radix).ok()?;
    let value = if negative { -magnitude } else { magnitude };
    Some(if radix == DECIMAL {
        value
    } else {
        wrapped(value, if suffixed { LONG_BITS } else { INT_BITS })
    })
}

const fn prefix_length(radix: u32) -> usize {
    match radix {
        DECIMAL => 0,
        OCTAL => 1,
        _ => 2,
    }
}

fn radix_of(digits: &str) -> u32 {
    let lower = digits.to_lowercase();
    if lower.starts_with("0x") {
        HEX
    } else if lower.starts_with("0b") {
        BINARY
    } else if digits.len() > 1 && digits.starts_with('0') {
        OCTAL
    } else {
        DECIMAL
    }
}

/// The two's complement value of `value` in `bits` bits.
fn wrapped(value: i128, bits: u32) -> i128 {
    let modulus = 1_i128 << bits;
    let low = value.rem_euclid(modulus);
    if low >= modulus >> 1 { low - modulus } else { low }
}

/// What a typed call's receiver must match; absent patterns place no limit.
pub struct Receiver {
    /// A pattern the whole receiver text matches.
    pub text: Option<JavaRegex>,
    /// A pattern the whole receiver type name matches.
    pub type_name: Option<JavaRegex>,
}

/// What a typed call's argument must meet.
pub struct Argument {
    /// Which argument.
    pub index: usize,
    /// Type names of which the argument has one.
    pub types: BTreeSet<String>,
    /// A pattern the whole argument text matches.
    pub text: Option<JavaRegex>,
}

/// Reports `receiver.method(...)` by the name, the receiver and one argument.
pub fn typed_call(method: JavaRegex, receiver: Receiver, argument: Argument) -> TypedFind {
    Box::new(move |root, facts| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| typed_reported(call, &method, &receiver, &argument, facts))
            .map(|call| call.span)
            .collect()
    })
}

fn typed_reported(
    call: &SyntaxNode,
    method: &JavaRegex,
    receiver: &Receiver,
    argument: &Argument,
    facts: &UnitTypeFacts,
) -> bool {
    let parts = &call.children;
    let (Some(target), Some(invoked)) = (
        parts.first().filter(|p| p.kind == EXPRESSION),
        parts.iter().find(|p| p.kind == METHOD_CALL),
    ) else {
        return false;
    };
    invoked
        .children
        .iter()
        .any(|c| c.kind == "identifier" && method.is_whole_match(&text(c)))
        && receiver
        .text
        .as_ref()
        .is_none_or(|p| p.is_whole_match(&text(target)))
        && receiver.type_name.as_ref().is_none_or(|p| {
            facts
                .type_of(&target.span)
                .is_some_and(|ty| p.is_whole_match(&ty.name))
        })
        && argument_fits(&invoked_arguments(invoked), argument, facts)
}

fn invoked_arguments(invoked: &SyntaxNode) -> Vec<&SyntaxNode> {
    descendants(invoked, "expressionList")
        .first()
        .map(|list| {
            list.children
                .iter()
                .filter(|c| c.kind == EXPRESSION)
                .collect()
        })
        .unwrap_or_default()
}

fn argument_fits(arguments: &[&SyntaxNode], argument: &Argument, facts: &UnitTypeFacts) -> bool {
    if argument.types.is_empty() && argument.text.is_none() {
        return true;
    }
    let Some(node) = arguments.get(argument.index) else {
        return false;
    };
    (argument.types.is_empty()
        || facts
        .type_of(&node.span)
        .is_some_and(|ty| argument.types.contains(&ty.name)))
        && argument
            .text
            .as_ref()
            .is_none_or(|p| p.is_whole_match(&text(node)))
}

/// What a call's arguments must meet for `call-arguments`.
pub struct CallCriteria {
    /// Types that declare the called method.
    pub declaring_types: BTreeSet<String>,
    /// Names of the called method.
    pub names: BTreeSet<String>,
    /// Type names the first argument has one of.
    pub argument_types: BTreeSet<String>,
    /// Whether the argument count must be odd.
    pub odd_arguments: bool,
    /// Whether `null` is passed for the varargs, where it could be an element as well as the array.
    pub null_varargs: bool,
    /// Whether `null` is passed for a non-null parameter.
    pub null_to_non_null: bool,
    /// Element types when a varargs call passes at most one element of them.
    pub vararg_element_types: BTreeSet<String>,
}

/// Reports calls by the shape of their arguments.
pub fn call_arguments_check(criteria: CallCriteria) -> TypedFind {
    Box::new(move |root, facts| {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .map(|visit| visit.node)
            .filter(|call| {
                facts
                    .call_target(&call.span)
                    .is_some_and(|target| arguments_meet(&criteria, call, target, facts))
            })
            .map(|call| call.span)
            .collect()
    })
}

fn arguments_meet(
    c: &CallCriteria,
    call: &SyntaxNode,
    target: &CallTarget,
    facts: &UnitTypeFacts,
) -> bool {
    let owner = target.declaring_type.as_ref().map(|t| t.name.as_str());
    let arguments = call_arguments(call);
    (c.declaring_types.is_empty() || owner.is_some_and(|o| c.declaring_types.contains(o)))
        && (c.names.is_empty() || c.names.contains(&target.name))
        && (!c.odd_arguments || arguments.len() % PAIR == 1)
        && (!c.null_varargs || passes_null_for_varargs(&arguments, target))
        && (c.argument_types.is_empty()
            || first_argument_of_type(&c.argument_types, &arguments, facts))
        && (!c.null_to_non_null || passes_null_to_non_null(&arguments, target))
        && (c.vararg_element_types.is_empty()
            || few_vararg_elements(&c.vararg_element_types, &arguments, target, facts))
}

fn first_argument_of_type(
    wanted: &BTreeSet<String>,
    arguments: &[&SyntaxNode],
    facts: &UnitTypeFacts,
) -> bool {
    arguments
        .first()
        .and_then(|a| facts.type_of(&a.span))
        .is_some_and(|ty| wanted.contains(&ty.name))
}

fn passes_null_to_non_null(arguments: &[&SyntaxNode], target: &CallTarget) -> bool {
    let annotated = &target.parameter_annotations;
    if annotated.is_empty() {
        return false;
    }
    arguments.iter().enumerate().any(|(index, argument)| {
        let names = &annotated[index.min(annotated.len() - 1)];
        text(argument) == "null"
            && names.iter().any(|a| {
                matches!(
                    a.rsplit('.').next().unwrap_or(a),
                    "NonNull" | "Nonnull" | "NotNull"
                )
            })
    })
}

fn few_vararg_elements(
    wanted: &BTreeSet<String>,
    arguments: &[&SyntaxNode],
    target: &CallTarget,
    facts: &UnitTypeFacts,
) -> bool {
    if !target.is_varargs || target.parameters.is_empty() {
        return false;
    }
    let fixed = target.parameters.len() - 1;
    match arguments.len().checked_sub(fixed) {
        Some(0) => true,
        Some(1) => arguments
            .last()
            .and_then(|a| facts.type_of(&a.span))
            .is_some_and(|ty| ty.array_depth == 0 && wanted.contains(&ty.name)),
        _ => false,
    }
}

fn passes_null_for_varargs(arguments: &[&SyntaxNode], target: &CallTarget) -> bool {
    target.is_varargs
        && !arguments.is_empty()
        && arguments.len() == target.parameters.len()
        && arguments.last().is_some_and(|a| text(a) == "null")
        && !target.parameters.last().is_some_and(crate::domain::checks::calls::call_match::takes_only_the_array)
}
