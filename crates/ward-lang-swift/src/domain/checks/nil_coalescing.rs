//! `swift-redundant-nil-coalescing`: `x ?? nil`. The operator flattens a double optional, so the
//! rule reports it only where a declaration in the file shows that `x` is a single optional, and is
//! silent where `x` may be a double optional or nothing shows what it is.
use super::nil_collections::Member;
use super::nil_declarations::{Declarations, Optionality, Read};
use super::trees::{child, compact, leaves, token};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// The check of the rule.
pub struct RedundantNilCoalescing {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for RedundantNilCoalescing {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let declarations = Declarations::of(root);
        let mut found = Vec::new();
        for &(expression, scope) in declarations.expressions() {
            let Some(operations) = child(expression, "binary_expressions") else { continue };
            for (index, operation) in operations.children.iter().enumerate() {
                if operation.kind != "binary_expression" || !coalesces_with_nil(operation) {
                    continue;
                }
                let lhs = left_operand(expression, &operations.children, index);
                if lhs.is_some_and(|lhs| optionality(&declarations, Read { scope, offset: lhs.span.start_offset() }, lhs) == Optionality::Single) {
                    found.push(RuleMatch::at(operation.span, self.message.clone()));
                }
            }
        }
        found
    }
}

/// `?? nil`: the operator is `??` and the right operand is the literal `nil`.
fn coalesces_with_nil(operation: &SyntaxNode) -> bool {
    let operand = child(operation, "prefix_expression").map(texts).unwrap_or_default();
    operator(operation) == ["?", "?"] && operand == ["nil"]
}

fn operator(operation: &SyntaxNode) -> Vec<&str> {
    child(operation, "binary_operator").map(texts).unwrap_or_default()
}

fn texts(node: &SyntaxNode) -> Vec<&str> {
    leaves(node).into_iter().filter_map(token).collect()
}

/// The left operand of the operation at `index`. `??` is right associative, and only assignment and
/// the conditional operator bind more loosely, so after any of the three the operand before is the
/// whole left side; after another operator it is part of a larger expression.
pub(super) fn left_operand<'a>(expression: &'a SyntaxNode, operations: &'a [SyntaxNode], index: usize) -> Option<&'a SyntaxNode> {
    let Some(previous) = index.checked_sub(1).map(|i| &operations[i]) else { return child(expression, "prefix_expression") };
    let looser = child(previous, "conditional_operator").is_some() || matches!(operator(previous).as_slice(), ["?", "?"] | ["="]);
    looser.then(|| child(previous, "prefix_expression")).flatten()
}

/// What `lhs` is when it is a declared name or `self.name`, a subscript or an optional member of
/// one, or a call of a function the file declares.
fn optionality(declarations: &Declarations<'_>, read: Read, lhs: &SyntaxNode) -> Optionality {
    let postfix = match lhs.children.as_slice() {
        [only] => only,
        [keyword, rest] if token(keyword) == Some("await") => rest,
        _ => return Optionality::Unknown,
    };
    if postfix.kind != "postfix_expression" {
        return Optionality::Unknown;
    }
    postfix_optionality(declarations, read, postfix)
}

/// [`optionality`] of a `postfix_expression`.
pub(super) fn postfix_optionality(declarations: &Declarations<'_>, read: Read, postfix: &SyntaxNode) -> Optionality {
    match postfix.children.as_slice() {
        [primary] if parenthesized(primary).is_some() => {
            parenthesized(primary).map_or(Optionality::Unknown, |inner| optionality(declarations, read, inner))
        }
        [callee, arguments] if arguments.kind == "function_call_argument_clause" => call(declarations, read, callee, arguments),
        // `items.first { … }` is `first(where:)`
        [callee, closure] if closure.kind == "trailing_closure" => match member(callee) {
            Some((receiver, "first")) => declarations.member(receiver, Member::FirstWhere, read),
            Some((receiver, "last")) => declarations.member(receiver, Member::LastWhere, read),
            _ => Optionality::Unknown,
        },
        [receiver, open, _, close] if token(open) == Some("[") && token(close) == Some("]") => {
            named(receiver).map_or(Optionality::Unknown, |name| declarations.element(name, read))
        }
        _ => match (named(postfix), member(postfix)) {
            (Some(name), _) => declarations.value(name, read),
            (None, Some((receiver, "first"))) => declarations.member(receiver, Member::First, read),
            (None, Some((receiver, "last"))) => declarations.member(receiver, Member::Last, read),
            _ => Optionality::Unknown,
        },
    }
}

/// What a call returns: of a function the file declares, or of a member that picks an element.
fn call(declarations: &Declarations<'_>, read: Read, callee: &SyntaxNode, arguments: &SyntaxNode) -> Optionality {
    if let Some(name) = named(callee) {
        return declarations.result(name, read);
    }
    let Some((receiver, name)) = member(callee) else { return Optionality::Unknown };
    let labels = child(arguments, "function_call_argument_list").map(|list| (list.children.len(), compact(list)));
    let picked = match (name, labels) {
        ("min", None) => Member::Min,
        ("max", None) => Member::Max,
        ("randomElement", None) => Member::RandomElement,
        ("popLast", None) => Member::PopLast,
        ("first", Some((1, text))) if text.starts_with("where:") => Member::FirstWhere,
        ("last", Some((1, text))) if text.starts_with("where:") => Member::LastWhere,
        _ => return Optionality::Unknown,
    };
    declarations.member(receiver, picked, read)
}

/// The receiver and the member name of `name.member` or `self.name.member`.
pub(super) fn member(postfix: &SyntaxNode) -> Option<(Name<'_>, &str)> {
    match postfix.children.as_slice() {
        [receiver, dot, identifier] if token(dot) == Some(".") => {
            let member = leaves(identifier).first().and_then(|leaf| token(leaf))?;
            named(receiver).map(|name| (name, member))
        }
        _ => None,
    }
}

/// The operand inside `(…)`, when the parentheses hold one plain operand.
fn parenthesized(primary: &SyntaxNode) -> Option<&SyntaxNode> {
    let inner = child(primary, "parenthesized_expression")?;
    let expression = child(inner, "expression")?;
    match expression.children.as_slice() {
        [operand] if operand.kind == "prefix_expression" => Some(operand),
        _ => None,
    }
}

/// A plain name, or `self.name`, as the file wrote it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Name<'a> {
    pub(super) text: &'a str,
    pub(super) on_self: bool,
}

pub(super) fn named(node: &SyntaxNode) -> Option<Name<'_>> {
    match texts(node).as_slice() {
        [text] if leaves(node).len() == 1 => Some(Name { text, on_self: false }),
        ["self", ".", text] => Some(Name { text, on_self: true }),
        _ => None,
    }
}
