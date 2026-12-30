//! What a condition proves about the immutable names it tests, when it holds and when it does not.
//! A name is a set of bits (see [`FIXED`]); a conjunction holds all the facts of its parts when
//! true, a disjunction only those that every part gives.

use super::File;
use crate::domain::checks::trees::{child, children, compact, leaves, token};
use std::collections::HashMap;
use ward_analysis_api::domain::ir::SyntaxNode;

/// One of a set of literals: safe for every sink.
pub(super) const FIXED: u8 = 1;
/// Numbers only.
pub(super) const DIGITS: u8 = 2;
/// ASCII (or hexadecimal) letters and numbers only: no character a parser reads.
pub(super) const WORD: u8 = 4;
/// No `/` and no `..`: one name of a path.
pub(super) const NAME: u8 = 8;
const NO_SLASH: u8 = 16;
const NO_DOTS: u8 = 32;

/// What holds of a value with the strongest proof `bits`: a literal is as safe as digits, digits as
/// an ASCII word, and a word as a plain name.
pub(super) fn implied(bits: u8) -> u8 {
    let mut bits = bits;
    for (strong, weak) in [(FIXED, DIGITS), (DIGITS, WORD), (WORD, NAME)] {
        if bits & strong != 0 {
            bits |= weak;
        }
    }
    if bits & NO_SLASH != 0 && bits & NO_DOTS != 0 {
        bits |= NAME;
    }
    bits
}

/// The facts of names, by the start of their declaration.
pub(super) type Facts = HashMap<usize, u8>;

/// What holds when a condition is true and when it is false.
#[derive(Default)]
pub(super) struct Truth {
    pub holds: Facts,
    pub fails: Facts,
}

impl Truth {
    fn negated(self) -> Self {
        Self { holds: self.fails, fails: self.holds }
    }

    fn holds(name: usize, bits: u8) -> Self {
        Self { holds: Facts::from([(name, implied(bits))]), fails: Facts::new() }
    }

    fn fails(name: usize, bits: u8) -> Self {
        Self::holds(name, bits).negated()
    }
}

fn union(mut facts: Facts, other: Facts) -> Facts {
    for (name, bits) in other {
        let entry = facts.entry(name).or_default();
        *entry = implied(*entry | bits);
    }
    facts
}

fn intersection(facts: Facts, other: &Facts) -> Facts {
    facts.into_iter().filter_map(|(name, bits)| other.get(&name).map(|with| (name, bits & with))).filter(|(_, bits)| *bits != 0).collect()
}

/// What the condition list of an `if`, `guard` or `while` proves. Several conditions all hold when
/// the list does; which one failed is not known when it does not.
pub(super) fn of_list(list: &SyntaxNode, file: &File) -> Truth {
    let conditions: Vec<_> = children(list, "condition").collect();
    let single = conditions.len() == 1;
    let mut found = Truth::default();
    for condition in conditions {
        let Some(truth) = child(condition, "expression").map(|e| of_expression(e, file)) else { continue };
        found.holds = union(found.holds, truth.holds);
        if single {
            found.fails = truth.fails;
        }
    }
    found
}

/// The operands of a flat binary expression with the operator before each but the first.
struct Flat<'a> {
    operands: Vec<&'a SyntaxNode>,
    operators: Vec<String>,
}

fn flat(expression: &SyntaxNode) -> Option<Flat<'_>> {
    let mut found = Flat { operands: vec![child(expression, "prefix_expression")?], operators: Vec::new() };
    let mut rest = child(expression, "binary_expressions");
    while let Some(node) = rest {
        rest = None;
        for part in &node.children {
            match part.kind.as_str() {
                "binary_expression" => {
                    found.operators.push(compact(child(part, "binary_operator")?));
                    found.operands.push(child(part, "prefix_expression")?);
                }
                "binary_expressions" => rest = Some(part),
                _ => return None,
            }
        }
    }
    Some(found)
}

/// `||` of `&&` of comparisons: any other operator proves nothing.
fn of_expression(expression: &SyntaxNode, file: &File) -> Truth {
    let Some(flat) = flat(expression) else { return Truth::default() };
    if flat.operators.iter().any(|o| !matches!(o.as_str(), "||" | "&&" | "==" | "!=")) {
        return Truth::default();
    }
    let mut alternatives: Vec<Vec<Truth>> = vec![Vec::new()];
    let mut at = 0;
    while at < flat.operands.len() {
        let comparison = flat.operators.get(at).filter(|o| matches!(o.as_str(), "==" | "!="));
        let truth = match comparison {
            Some(operator) => compared(flat.operands[at], operator, flat.operands[at + 1], file),
            None => of_operand(flat.operands[at], file),
        };
        at += if comparison.is_some() { 2 } else { 1 };
        if let Some(last) = alternatives.last_mut() {
            last.push(truth);
        }
        if flat.operators.get(at - 1).is_some_and(|o| o == "||") {
            alternatives.push(Vec::new());
        }
    }
    let mut parts = alternatives.into_iter().map(all);
    let first = parts.next().unwrap_or_default();
    parts.fold(first, |found, next| Truth { holds: intersection(found.holds, &next.holds), fails: union(found.fails, next.fails) })
}

/// The facts of a conjunction.
fn all(parts: Vec<Truth>) -> Truth {
    let mut parts = parts.into_iter();
    let first = parts.next().unwrap_or_default();
    parts.fold(first, |found, next| Truth { holds: union(found.holds, next.holds), fails: intersection(found.fails, &next.fails) })
}

fn compared(left: &SyntaxNode, operator: &str, right: &SyntaxNode, file: &File) -> Truth {
    let name = match (file.name(left), file.name(right)) {
        (Some(name), None) if is_literal(right) => name,
        (None, Some(name)) if is_literal(left) => name,
        _ => return Truth::default(),
    };
    let truth = Truth::holds(name, FIXED);
    if operator == "==" { truth } else { truth.negated() }
}

/// `!operand`, `(condition)` or a call that tests a name.
fn of_operand(operand: &SyntaxNode, file: &File) -> Truth {
    if let Some(prefix) = child(operand, "prefix_operator") {
        if compact(prefix) != "!" {
            return Truth::default();
        }
        return child(operand, "postfix_expression").map_or_else(Truth::default, |p| of_postfix(p, file)).negated();
    }
    child(operand, "postfix_expression").map_or_else(Truth::default, |p| of_postfix(p, file))
}

fn of_postfix(node: &SyntaxNode, file: &File) -> Truth {
    if let [primary] = node.children.as_slice()
        && let Some(inner) = child(primary, "parenthesized_expression")
    {
        return child(inner, "expression").map_or_else(Truth::default, |e| of_expression(e, file));
    }
    let Some(call) = MethodCall::of(node) else { return Truth::default() };
    match (call.method.as_str(), call.argument) {
        ("contains", Argument::Value(argument)) => contains(call.receiver, argument, file),
        ("allSatisfy", argument) => satisfies(call.receiver, &argument, file),
        _ => Truth::default(),
    }
}

/// The single argument of a method call, or its closure.
pub(super) enum Argument<'a> {
    Value(&'a SyntaxNode),
    Closure(&'a SyntaxNode),
}

/// `receiver.method(value)` or `receiver.method { … }`.
pub(super) struct MethodCall<'a> {
    pub receiver: &'a SyntaxNode,
    pub method: String,
    pub argument: Argument<'a>,
}

impl<'a> MethodCall<'a> {
    pub(super) fn of(node: &'a SyntaxNode) -> Option<Self> {
        let [chain, clause] = node.children.as_slice() else { return None };
        let [receiver, dot, method] = chain.children.as_slice() else { return None };
        if dot.kind != "'.'" {
            return None;
        }
        let argument = match clause.kind.as_str() {
            "trailing_closure" => Argument::Closure(clause),
            "function_call_argument_clause" => {
                let arguments: Vec<_> = children(child(clause, "function_call_argument_list")?, "function_call_argument").collect();
                let [argument] = arguments[..] else {
                    return None;
                };
                if child(argument, "label_identifier").is_some() {
                    return None;
                }
                Argument::Value(child(argument, "expression")?)
            }
            _ => return None,
        };
        Some(Self { receiver, method: compact(method), argument })
    }
}

/// `list.contains(name)` of a list of literals, or `name.contains("/")` and `name.contains("..")`
/// of a string.
fn contains(receiver: &SyntaxNode, argument: &SyntaxNode, file: &File) -> Truth {
    if file.declares("contains") {
        return Truth::default();
    }
    if file.is_constant_collection(receiver) {
        return file.name(argument).map_or_else(Truth::default, |name| Truth::holds(name, FIXED));
    }
    let Some(name) = file.name(receiver).filter(|name| file.is_string(*name)) else { return Truth::default() };
    match literal_text(argument) {
        Some("\"/\"") => Truth::fails(name, NO_SLASH),
        Some("\"..\"") => Truth::fails(name, NO_DOTS),
        _ => Truth::default(),
    }
}

fn satisfies(receiver: &SyntaxNode, predicate: &Argument, file: &File) -> Truth {
    if file.declares("allSatisfy") {
        return Truth::default();
    }
    match (file.name(receiver), characters(predicate, file)) {
        (Some(name), Some(bits)) => Truth::holds(name, bits),
        _ => Truth::default(),
    }
}

/// What every character that the predicate accepts is, as the bit of the strongest proof.
pub(super) fn characters(predicate: &Argument, file: &File) -> Option<u8> {
    let node = match predicate {
        Argument::Value(node) | Argument::Closure(node) => node,
    };
    let tokens: Vec<&str> = leaves(node).into_iter().filter_map(token).collect();
    match tokens.as_slice() {
        ["\\", ".", property] => class_of(&[property], false, file),
        ["{", name, "in", body @ .., "}"] => closure_class(body, name, file),
        ["{", body @ .., "}"] => closure_class(body, "$0", file),
        _ => None,
    }
}

/// `$0.isA || $0.isB`, alone or together with `$0.isASCII &&`.
fn closure_class(tokens: &[&str], parameter: &str, file: &File) -> Option<u8> {
    let text = tokens.concat();
    let ascii = format!("{parameter}.isASCII");
    let (body, ascii) = match text.strip_prefix(&format!("{ascii}&&")).or_else(|| text.strip_suffix(&format!("&&{ascii}"))) {
        Some(rest) => (rest, true),
        None => (text.as_str(), false),
    };
    let grouped = body.strip_prefix('(').and_then(|b| b.strip_suffix(')'));
    // without parentheses `&&` binds to one side of a `||` only
    let ascii = ascii && (grouped.is_some() || !body.contains("||"));
    let body = grouped.unwrap_or(body);
    let member = format!("{parameter}.");
    let properties: Option<Vec<&str>> = body.split("||").map(|part| part.strip_prefix(member.as_str())).collect();
    class_of(&properties?.iter().collect::<Vec<_>>(), ascii, file)
}

/// The proof of a character that has one of `properties`. A letter that is not ASCII can begin a
/// grapheme that holds a metacharacter after it, so it proves a path name only; a number cannot.
fn class_of(properties: &[&&str], ascii: bool, file: &File) -> Option<u8> {
    let mut bits = DIGITS;
    for property in properties {
        let found = match **property {
            "isNumber" | "isWholeNumber" => DIGITS,
            "isHexDigit" => WORD,
            "isLetter" => {
                if ascii {
                    WORD
                } else {
                    NAME
                }
            }
            _ => return None,
        };
        if file.declares(property) {
            return None;
        }
        bits = bits.max(found);
    }
    Some(bits)
}

/// The text of a string or number literal that interpolates nothing.
pub(super) fn literal_text(node: &SyntaxNode) -> Option<&str> {
    let mut current = node;
    loop {
        match current.children.as_slice() {
            [only] if current.kind != "literal" => current = only,
            [only] if current.kind == "literal" => {
                let leaf = leaves(only);
                let [value] = leaf.as_slice() else { return None };
                return token(value).filter(|text| !text.contains("\\(") && !text.contains("\\#"));
            }
            _ => return None,
        }
    }
}

/// Whether `node` is only a literal: a string without interpolation, or a number.
pub(super) fn is_literal(node: &SyntaxNode) -> bool {
    literal_text(node).is_some()
}
