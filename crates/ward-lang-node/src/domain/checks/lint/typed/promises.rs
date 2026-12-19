//! The typed checks of promises: awaited primitives, floating promises and misused promises.

use super::void_promises::void_promises;
use super::{
    ARGUMENTS, EXPRESSION, SEQUENCE, TypedFind, children, is_maybe_awaitable, is_primitive,
    is_promise, is_untyped, type_of,
};
use crate::domain::checks::lint::text::{
    INFIX_PARTS, has_token, is_token, java_trim, last, nodes_of, text_of,
};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_api::domain::types::{FactKind, TypeRef, UnitTypeFacts};
use ward_analysis_engine::domain::rule::RuleMatch;

const AGGREGATORS: [&str; 4] = [
    "Promise.all",
    "Promise.allSettled",
    "Promise.any",
    "Promise.race",
];

/// Whether the known type of `node` is a primitive that is not `any` or `unknown`.
fn is_known_primitive(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    type_of(types, node).is_some_and(|ty| is_primitive(ty) && !is_untyped(ty))
}

/// Reports an `await` of a value whose known type is a primitive, and a primitive element of the
/// array that a `Promise` aggregator receives. With `allow-mixed-promise-arrays`, an aggregator
/// whose array also holds a value that may be a promise is not reported.
#[derive(Debug, Clone)]
pub struct AwaitThenableCheck {
    allow_mixed_promise_arrays: bool,
    message: String,
}

impl AwaitThenableCheck {
    /// The check with the rule's option and message.
    #[must_use]
    pub const fn new(allow_mixed_promise_arrays: bool, message: String) -> Self {
        Self {
            allow_mixed_promise_arrays,
            message,
        }
    }

    fn awaits<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        nodes_of(root, EXPRESSION)
            .into_iter()
            .filter(|node| match node.children.as_slice() {
                [keyword, operand] => {
                    is_token(Some(keyword), "await") && is_known_primitive(types, operand)
                }
                _ => false,
            })
            .collect()
    }

    /// The primitive elements of the array literal that an aggregator receives first.
    fn aggregator_input<'a>(
        &self,
        types: &UnitTypeFacts,
        arguments: &'a SyntaxNode,
    ) -> Vec<&'a SyntaxNode> {
        let elements = first_array_elements(arguments);
        let mixed = elements
            .iter()
            .filter_map(|element| type_of(types, element))
            .any(is_maybe_awaitable);
        if self.allow_mixed_promise_arrays && mixed {
            return Vec::new();
        }
        elements
            .into_iter()
            .filter(|element| is_known_primitive(types, element))
            .collect()
    }
}

/// The value expressions of the array literal that is the first argument, or none.
fn first_array_elements(arguments: &SyntaxNode) -> Vec<&SyntaxNode> {
    let array = children(arguments, "argumentList")
        .next()
        .and_then(|list| children(list, "argument").next())
        .and_then(|argument| children(argument, EXPRESSION).next())
        .and_then(|value| children(value, "arrayLiteral").next());
    array.map_or_else(Vec::new, |array| {
        children(array, "elementList")
            .flat_map(|list| children(list, "arrayElement"))
            .flat_map(|element| children(element, EXPRESSION))
            .collect()
    })
}

impl TypedFind for AwaitThenableCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Self::awaits(types, root);
        for call in nodes_of(root, EXPRESSION) {
            if let [callee, arguments] = call.children.as_slice()
                && arguments.kind == ARGUMENTS
                && AGGREGATORS.contains(&text_of(callee).as_str())
            {
                found.extend(self.aggregator_input(types, arguments));
            }
        }
        found
            .into_iter()
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

/// Reports an expression statement that calls a promise and neither awaits nor handles it.
#[derive(Debug, Clone)]
pub struct FloatingPromiseCheck {
    ignore_void: bool,
    ignore_iife: bool,
    message: String,
}

impl FloatingPromiseCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(ignore_void: bool, ignore_iife: bool, message: String) -> Self {
        Self {
            ignore_void,
            ignore_iife,
            message,
        }
    }

    /// The call of a statement that is a single expression.
    fn call_of<'a>(&self, statement: &'a SyntaxNode) -> Option<&'a SyntaxNode> {
        let sequence = statement
            .children
            .first()
            .filter(|first| first.kind == SEQUENCE)?;
        let [first] = sequence.children.as_slice() else {
            return None;
        };
        let mut expression = first;
        if let [keyword, operand] = expression.children.as_slice()
            && is_token(Some(keyword), "void")
        {
            if self.ignore_void {
                return None;
            }
            expression = operand;
        }
        match expression.children.as_slice() {
            [_, arguments] if arguments.kind == ARGUMENTS => Some(expression),
            _ => None,
        }
    }

    fn is_floating(&self, types: &UnitTypeFacts, call: &SyntaxNode) -> bool {
        if !type_of(types, call).is_some_and(is_promise) {
            return false;
        }
        let callee = &call.children[0];
        if self.ignore_iife && text_of(callee).starts_with('(') {
            return false;
        }
        !handled(callee, &text_of(&call.children[1]))
    }
}

/// A promise handled by `.catch(...)` or by `.then` with a rejection handler.
fn handled(callee: &SyntaxNode, arguments: &str) -> bool {
    if callee.children.len() != INFIX_PARTS {
        return false;
    }
    let member = text_of(&callee.children[2]);
    member == "catch" || (member == "then" && arguments.contains(','))
}

impl TypedFind for FloatingPromiseCheck {
    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        nodes_of(root, "expressionStatement")
            .into_iter()
            .filter_map(|statement| self.call_of(statement))
            .filter(|call| self.is_floating(types, call))
            .map(|call| RuleMatch::at(call.span, self.message.clone()))
            .collect()
    }
}

/// Reports a promise where a value is expected: an `if` condition, an object spread, or a
/// promise-returning function passed where a void return is expected.
#[derive(Debug, Clone)]
pub struct MisusedPromiseCheck {
    checks_conditionals: bool,
    checks_spreads: bool,
    checks_void_return: bool,
    message: String,
}

impl MisusedPromiseCheck {
    /// The check with the rule's options and message.
    #[must_use]
    pub const fn new(
        checks_conditionals: bool,
        checks_spreads: bool,
        checks_void_return: bool,
        message: String,
    ) -> Self {
        Self {
            checks_conditionals,
            checks_spreads,
            checks_void_return,
            message,
        }
    }

    fn conditions<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        nodes_of(root, "ifStatement")
            .into_iter()
            .flat_map(|statement| children(statement, SEQUENCE))
            .filter(|condition| is_always_promise_value(types, condition))
            .collect()
    }

    fn spreads<'a>(types: &UnitTypeFacts, root: &'a SyntaxNode) -> Vec<&'a SyntaxNode> {
        nodes_of(root, "propertyAssignment")
            .into_iter()
            .filter(|property| has_token(property, "..."))
            .filter_map(last)
            .filter(|operand| operand.kind == EXPRESSION && is_always_promise_value(types, operand))
            .collect()
    }
}

fn is_always_promise_value(types: &UnitTypeFacts, node: &SyntaxNode) -> bool {
    type_of(types, node).is_some_and(is_always_promise)
}

/// A union is a promise only when every part is one; `Promise<T> | null` is a presence check.
fn is_always_promise(ty: &TypeRef) -> bool {
    ty.array_depth == 0
        && union_parts(&ty.name)
            .into_iter()
            .all(|part| part == "Promise" || part.starts_with("Promise<"))
}

/// Splits a printed type at the `|` outside brackets, braces and parentheses.
pub(super) fn union_parts(name: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0_i32;
    let mut start = 0;
    for (index, c) in name.char_indices() {
        match c {
            '<' | '(' | '{' | '[' => depth += 1,
            '>' | ')' | '}' | ']' => depth -= 1,
            '|' if depth == 0 => {
                parts.push(java_trim(&name[start..index]));
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(java_trim(&name[start..]));
    parts
}

impl TypedFind for MisusedPromiseCheck {
    fn kinds(&self) -> Vec<FactKind> {
        if self.checks_void_return {
            vec![FactKind::Type, FactKind::Call]
        } else {
            vec![FactKind::Type]
        }
    }

    fn find(&self, root: &SyntaxNode, types: &UnitTypeFacts) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        if self.checks_conditionals {
            found.extend(Self::conditions(types, root));
        }
        if self.checks_spreads {
            found.extend(Self::spreads(types, root));
        }
        if self.checks_void_return {
            found.extend(void_promises(root, types));
        }
        found
            .into_iter()
            .map(|node| RuleMatch::at(node.span, self.message.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_union_splits_outside_brackets() {
        assert_eq!(
            union_parts("Promise<A | B> | null"),
            vec!["Promise<A | B>", "null"]
        );
        let ty = TypeRef::of("Promise<void> | Promise<number>").expect("a type");
        assert!(is_always_promise(&ty));
        assert!(!is_always_promise(
            &TypeRef::of("Promise<void> | null").expect("a type")
        ));
    }
}
