//! What is known of the receiver of a member call that ends in a lambda: whether no member of it
//! can take that lambda anywhere but last, so the function of the standard library is the callee.
use super::callee::Args;
use super::scopes::plain_type;
use super::variables::{Variable, variable};
use super::visibility::{Callee, File, Lookup};
use super::{child, operand};
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const OPERATION: &str = "postfixUnaryOperation";

/// The functions of the standard library that build a collection, an array or a string.
const BUILDERS: [&str; 26] = [
    "listOf", "setOf", "mapOf", "mutableListOf", "mutableSetOf", "mutableMapOf", "arrayOf", "arrayListOf",
    "hashMapOf", "hashSetOf", "linkedMapOf", "linkedSetOf", "emptyList", "emptySet", "emptyMap", "emptyArray",
    "listOfNotNull", "sequenceOf", "buildList", "buildSet", "buildMap", "buildString", "intArrayOf",
    "longArrayOf", "byteArrayOf", "charArrayOf",
];
/// The functions of the standard library that give a collection or a string when their receiver is
/// one.
const RETURNING: [&str; 25] = [
    "map", "mapNotNull", "mapIndexed", "flatMap", "filter", "filterNot", "filterNotNull", "filterIndexed",
    "filterIsInstance", "sorted", "sortedBy", "sortedDescending", "sortedByDescending", "distinct",
    "distinctBy", "take", "drop", "takeWhile", "dropWhile", "reversed", "toList", "toSet", "toMutableList",
    "onEach", "associateBy",
];

/// A member call: its name, its arguments and the functions of the standard library.
pub(super) struct MemberCall<'n> {
    pub(super) name: &'n str,
    pub(super) args: &'n Args,
    /// The functions of the standard library that take their lambda last.
    pub(super) standard: &'n BTreeSet<String>,
}

/// The receiver of the member call whose operation ends `ancestors`, as the source writes it.
pub(super) enum Written<'n, 'a> {
    /// One expression, the head of its postfix.
    Head(&'a SyntaxNode, &'n [&'a SyntaxNode]),
    /// The result of a call, with the ancestors of the postfix that makes it.
    Call(&'a SyntaxNode, &'n [&'a SyntaxNode]),
    /// Anything else, such as a property read through another value.
    Other,
}

pub(super) fn written<'n, 'a>(ancestors: &'n [&'a SyntaxNode]) -> Written<'n, 'a> {
    let [above @ .., outer, operation] = ancestors else { return Written::Other };
    let Some(head) = outer.children.first() else { return Written::Other };
    let qualified = above.last().is_some_and(|parent| parent.kind == OPERATION);
    let at = outer.children.iter().position(|part| std::ptr::eq(part, *operation));
    let calls = outer.children.get(1).is_some_and(|part| child(part, "callSuffix").is_some());
    match at {
        Some(1) if !qualified => Written::Head(head, above),
        Some(2) if calls => Written::Call(outer, above),
        _ => Written::Other,
    }
}

fn is_literal(head: &SyntaxNode) -> bool {
    matches!(operand(head).kind.as_str(), "literalConstant" | "stringLiteral")
}

/// The expression that `head` puts in parentheses.
fn parenthesized(head: &SyntaxNode) -> Option<&SyntaxNode> {
    let group = operand(head);
    if group.kind != "parenthesizedExpression" {
        return None;
    }
    child(group, "expression").map(operand)
}

/// The operator or infix function that builds a range between the two operands of `node`.
fn range_operator(node: &SyntaxNode) -> Option<String> {
    let [left, operator, _] = node.children.as_slice() else { return None };
    let integer = operand(left).kind == "literalConstant"
        && text(left).chars().all(|c| c.is_ascii_digit() || c == '_');
    match node.kind.as_str() {
        "rangeExpression" if integer => Some("..".to_owned()),
        "infixFunctionCall" if integer && text(operator) == "until" => Some("until".to_owned()),
        _ => None,
    }
}

/// The type written for the name that `head` is, when the declaration it names writes one.
fn declared_of<'a>(file: &File<'a>, head: &SyntaxNode, ancestors: &[&'a SyntaxNode]) -> Option<String> {
    let value = operand(head);
    if value.kind != "simpleIdentifier" {
        return None;
    }
    match variable(file, value, ancestors).0 {
        Variable::Typed(ty) => plain_type(ty),
        Variable::Absent | Variable::Unread | Variable::SetFrom(_) => None,
    }
}

impl<'a> File<'a> {
    /// Whether the receiver of the call, whose operation ends `ancestors`, is known to take the
    /// lambda last: by the members the file declares, or because no member of it has that name and
    /// the function of the standard library does.
    pub(super) fn receiver_takes_last(&self, call: &MemberCall<'_>, ancestors: &[&'a SyntaxNode]) -> bool {
        if let Some(class) = self.instance_of(ancestors) {
            return match self.instance_reaches(class, &Lookup::new(call.name, call.args)) {
                None => self.extends_standard(call),
                Some(Callee::Declared(found)) => found.iter().all(|signature| signature.takes_last(call.args.count())),
                Some(_) => false,
            };
        }
        match written(ancestors) {
            Written::Head(head, above) => self.head_takes_last(call, head, above),
            Written::Call(postfix, above) => self.yields_standard(postfix, above) && self.extends_standard(call),
            Written::Other => false,
        }
    }

    fn head_takes_last(&self, call: &MemberCall<'_>, head: &'a SyntaxNode, above: &[&'a SyntaxNode]) -> bool {
        if is_literal(head) || self.is_integer_range(head) {
            return self.extends_standard(call);
        }
        if declared_of(self, head, above).is_some_and(|ty| self.is_standard_type(&ty)) {
            return self.extends_standard(call);
        }
        let members = self.types.members_of(&head.span);
        members.is_some_and(|members| !self.may_have(members, call.name)) && self.extends_standard(call)
    }

    /// Whether `head` is a range from an integer literal in parentheses, as `(0 until n)` or
    /// `(0..n)`, which the standard library builds: `until` is its function unless the file
    /// declares or imports another.
    fn is_integer_range(&self, head: &SyntaxNode) -> bool {
        let Some(inner) = parenthesized(head) else { return false };
        range_operator(inner).is_some_and(|operator| {
            operator != "until" || (!self.functions.contains("until") && !self.imports_from_elsewhere("until"))
        })
    }

    /// Whether the name is a function of the standard library that takes its lambda last, and no
    /// import or extension of the file puts another in its place.
    fn extends_standard(&self, call: &MemberCall<'_>) -> bool {
        call.standard.contains(call.name)
            && !self.imports_from_elsewhere(call.name)
            && self.extensions(call.name).all(|signature| !signature.accepts(call.args) || signature.takes_last(call.args.count()))
    }

    /// Whether the call of `postfix`, with `above` around it, gives a collection or a string of the
    /// standard library.
    fn yields_standard(&self, postfix: &'a SyntaxNode, above: &[&'a SyntaxNode]) -> bool {
        let [head, operation, ..] = postfix.children.as_slice() else { return false };
        let (name, Some(suffix)) = (text(operand(head)), child(operation, "callSuffix")) else { return false };
        if above.last().is_some_and(|parent| parent.kind == OPERATION) {
            return RETURNING.contains(&name.as_str())
                && !self.imports_from_elsewhere(&name)
                && self.extensions(&name).next().is_none()
                && self.is_standard_value(above);
        }
        if !BUILDERS.contains(&name.as_str()) {
            return false;
        }
        match self.resolve(&name, &Args::of(suffix), above) {
            Callee::Free => true,
            Callee::Imported(path) => path.starts_with("kotlin."),
            Callee::Declared(_) | Callee::Value | Callee::Hidden => false,
        }
    }

    /// Whether the receiver of the call whose operation ends `ancestors` is a value of a type of
    /// the standard library.
    fn is_standard_value(&self, ancestors: &[&'a SyntaxNode]) -> bool {
        match written(ancestors) {
            Written::Head(head, above) => {
                is_literal(head) || self.is_integer_range(head) || declared_of(self, head, above).is_some_and(|ty| self.is_standard_type(&ty))
            }
            Written::Call(postfix, above) => self.yields_standard(postfix, above),
            Written::Other => false,
        }
    }
}
