//! Reads what the body of an `equals(Object)` declared in a source does, from its syntax tree.
use super::jtype::OBJECT;
use super::members::Member;
use super::model::{JvmMethod, OnlyReturn, RawEquals};
use super::scope::Exists;
use super::syntax::{child, children, text, token};
use super::written::Written;
use std::collections::BTreeSet;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// The parts of a parenthesized expression, a binary expression and a member access.
const THREE: usize = 3;
/// The parts of a cast: `(`, the type, `)` and the operand.
const CAST: usize = 4;
/// Where the first branch of an `if` statement stands among its parts.
const THEN: usize = 4;

/// Fills [`JvmMethod::equals`] for the `equals(Object)` among `methods`, whose body and those of
/// the accessors it calls are among `members`.
pub(super) fn read_bodies(members: &[Member<'_>], methods: &mut [JvmMethod], exists: Exists<'_>) {
    let body_of = |wanted: &str| {
        members
            .iter()
            .find(|m| m.method.as_ref().is_some_and(|method| method.name == wanted && method.params.is_empty()))
            .and_then(|m| m.body)
    };
    for method in methods.iter_mut().filter(|m| m.is_object_equals()) {
        let member = members.iter().find(|m| m.method.as_ref().is_some_and(JvmMethod::is_object_equals));
        method.equals = member.and_then(|m| Some(summary(m.body?, &m.params.first()?.name, &body_of, &Written { scope: &m.scope, exists })));
    }
}

/// Whether equality needs `super.equals` of the argument to be true in the `equals` declaration
/// `method`.
pub(crate) fn declaration_requires_super(method: &SyntaxNode) -> bool {
    let parameter = child(method, "formalParameters")
        .and_then(|list| child(list, "formalParameter"))
        .and_then(|formal| child(formal, "variableDeclaratorId"))
        .map(text);
    let body = child(method, "methodBody").and_then(|b| child(b, "block"));
    parameter.zip(body).is_some_and(|(parameter, body)| requires_super(body, &parameter))
}

fn summary<'a>(body: &'a SyntaxNode, parameter: &str, body_of: &dyn Fn(&str) -> Option<&'a SyntaxNode>, written: &Written<'_>) -> RawEquals {
    let only = only_return(body);
    let nodes = nodes(body);
    RawEquals {
        only: only.and_then(|e| match e {
            e if compares_this(e, parameter) => Some(OnlyReturn::Identity),
            e if is_super_equals(e, parameter) => Some(OnlyReturn::AsksSuper),
            _ => None,
        }),
        compares_class: nodes.iter().any(|e| compares_classes(e, parameter)),
        requires_super: requires_super(body, parameter),
        accepts: accepts(&nodes, parameter, &rejected(body, parameter), written),
        accessors: accessors(body, parameter, body_of),
    }
}

/// `node` and every node below it.
fn nodes(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = vec![node];
    let mut at = 0;
    while let Some(next) = found.get(at).copied() {
        found.extend(next.children.iter());
        at += 1;
    }
    found
}

/// `expression` without the parentheses around it.
fn strip(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [open, inner, _] if token(open) == "(" => strip(inner),
            _ => expression,
        },
        _ => expression,
    }
}

/// The only part of the `primary` an expression is.
fn atom(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    match strip(expression).children.as_slice() {
        [primary] if primary.kind == "primary" && primary.children.len() == 1 => primary.children.first(),
        _ => None,
    }
}

fn is_keyword(expression: &SyntaxNode, keyword: &str) -> bool {
    atom(expression).is_some_and(|a| token(a) == keyword)
}

fn is_name(expression: &SyntaxNode, name: &str) -> bool {
    atom(expression).is_some_and(|a| a.kind == "identifier" && text(a) == name)
}

/// The operands of `expression` when it applies one of `operators` to two of them.
fn binary<'a>(expression: &'a SyntaxNode, operators: &[&str]) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    match strip(expression).children.as_slice() {
        [left, operator, right] if operators.contains(&token(operator)) => Some((left, right)),
        _ => None,
    }
}

/// The operands a chain of `operator` joins, `expression` itself when it is no such chain.
fn operands<'a>(expression: &'a SyntaxNode, operator: &str) -> Vec<&'a SyntaxNode> {
    match binary(expression, &[operator]) {
        Some((left, right)) => [operands(left, operator), operands(right, operator)].concat(),
        None => vec![strip(expression)],
    }
}

/// A call: what it is made on, its name, and its arguments.
struct Call<'a> {
    receiver: Option<&'a SyntaxNode>,
    name: String,
    arguments: Vec<&'a SyntaxNode>,
}

fn call(expression: &SyntaxNode) -> Option<Call<'_>> {
    let (receiver, method) = match expression.children.as_slice() {
        [method] => (None, method),
        [receiver, dot, method] if token(dot) == "." => (Some(receiver), method),
        _ => return None,
    };
    if method.kind != "methodCall" {
        return None;
    }
    let list = child(method, "arguments").and_then(|a| child(a, "expressionList"));
    Some(Call {
        receiver,
        name: child(method, "identifier").map(text).unwrap_or_default(),
        arguments: list.map(|l| children(l, "expression")).unwrap_or_default(),
    })
}

fn is_super_equals(expression: &SyntaxNode, parameter: &str) -> bool {
    call(strip(expression)).is_some_and(|c| {
        c.name == "equals" && c.receiver.is_some_and(|r| is_keyword(r, "super")) && matches!(c.arguments.as_slice(), [only] if is_name(only, parameter))
    })
}

/// The expression of a `return` statement.
fn returned(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    match statement.children.as_slice() {
        [keyword, expression, ..] if statement.kind == "statement" && token(keyword) == "return" && expression.kind == "expression" => Some(expression),
        _ => None,
    }
}

/// What the body returns when it does nothing else.
fn only_return(body: &SyntaxNode) -> Option<&SyntaxNode> {
    match children(body, "blockStatement").as_slice() {
        [only] => child(only, "statement").and_then(returned),
        _ => None,
    }
}

fn compares_this(expression: &SyntaxNode, parameter: &str) -> bool {
    binary(expression, &["=="])
        .is_some_and(|(l, r)| (is_keyword(l, "this") && is_name(r, parameter)) || (is_name(l, parameter) && is_keyword(r, "this")))
}

/// Whether `expression` casts `parameter` to a type.
fn is_cast_of(expression: &SyntaxNode, parameter: &str) -> bool {
    let parts = &strip(expression).children;
    parts.len() == CAST && token(&parts[0]) == "(" && parts[1].kind == "typeType" && is_name(&parts[3], parameter)
}

/// Whether the call `made` is `getClass()`, and then whether on the argument or on `this`.
fn class_asked(made: &SyntaxNode, parameter: &str) -> Option<bool> {
    let found = call(strip(made)).filter(|c| c.name == "getClass" && c.arguments.is_empty())?;
    match found.receiver {
        None => Some(false),
        Some(r) if is_keyword(r, "this") => Some(false),
        Some(r) if is_name(r, parameter) || is_cast_of(r, parameter) => Some(true),
        Some(_) => None,
    }
}

fn compares_classes(expression: &SyntaxNode, parameter: &str) -> bool {
    if expression.kind != "expression" || expression.children.len() != THREE {
        return false;
    }
    binary(expression, &["==", "!="]).is_some_and(|(l, r)| {
        class_asked(l, parameter).zip(class_asked(r, parameter)).is_some_and(|(a, b)| a != b)
    })
}

/// Whether equality cannot hold without `super.equals` of the argument: every return of the body
/// itself is `false`, asks for it in a conjunct, is the `true` of `this == o`, or comes after a
/// statement of the body that returns false without it; and one asks or comes after.
fn requires_super(body: &SyntaxNode, parameter: &str) -> bool {
    let mut rejected = false;
    let mut needed = false;
    for statement in children(body, "blockStatement") {
        let mut returns = Vec::new();
        own_returns(statement, parameter, &mut returns);
        for expression in returns {
            if rejected || operands(expression, "&&").iter().any(|c| is_super_equals(c, parameter)) {
                needed = true;
            } else if text(expression) != "false" {
                return false;
            }
        }
        rejected = rejected || child(statement, "statement").is_some_and(|s| rejects_without_super(s, parameter));
    }
    needed
}

/// Adds what `node` itself returns, leaving out the bodies of lambdas and classes and the
/// `return true` that `if (this == o)` guards.
fn own_returns<'a>(node: &'a SyntaxNode, parameter: &str, found: &mut Vec<&'a SyntaxNode>) {
    if matches!(node.kind.as_str(), "lambdaExpression" | "classBodyDeclaration" | "interfaceBodyDeclaration") {
        return;
    }
    found.extend(returned(node));
    let shortcut = is_identity_shortcut(node, parameter);
    for (at, next) in node.children.iter().enumerate() {
        if !(shortcut && at == THEN) {
            own_returns(next, parameter, found);
        }
    }
}

/// Whether `statement` is an `if` that returns true when the argument is `this`.
fn is_identity_shortcut(statement: &SyntaxNode, parameter: &str) -> bool {
    let [keyword, _, condition, _, then, ..] = statement.children.as_slice() else { return false };
    statement.kind == "statement" && token(keyword) == "if" && compares_this(condition, parameter) && returns_literal(then, "true")
}

/// Whether `statement` returns false whenever `super.equals` of the argument is false.
fn rejects_without_super(statement: &SyntaxNode, parameter: &str) -> bool {
    let [keyword, _, condition, _, then, ..] = statement.children.as_slice() else { return false };
    statement.kind == "statement"
        && token(keyword) == "if"
        && returns_literal(then, "false")
        && operands(condition, "||").iter().any(|d| match d.children.as_slice() {
            [not, operand] => token(not) == "!" && is_super_equals(operand, parameter),
            _ => false,
        })
}

/// Whether `statement` does nothing but return the literal `value`.
fn returns_literal(statement: &SyntaxNode, value: &str) -> bool {
    if let Some(block) = child(statement, "block") {
        return only_return(block).is_some_and(|e| text(e) == value);
    }
    returned(statement).is_some_and(|e| text(e) == value)
}

/// The children of an `if` statement without `else`.
const IF_WITHOUT_ELSE: usize = 5;

/// The tests of an `if` whose branch answers false: `if (other instanceof X) return false;`.
fn rejected(body: &SyntaxNode, parameter: &str) -> Vec<Span> {
    nodes(body)
        .into_iter()
        .filter(|node| node.kind == "statement" && node.children.len() >= IF_WITHOUT_ELSE && token(&node.children[0]) == "if")
        .filter(|node| matches!(text(&node.children[IF_WITHOUT_ELSE - 1]).as_str(), "returnfalse;" | "{returnfalse;}"))
        .flat_map(|node| nodes(&node.children[2]))
        .filter(|test| matches!(test.children.as_slice(), [tested, operator, _] if token(operator) == "instanceof" && is_name(tested, parameter)))
        .map(|test| test.span)
        .collect()
}

/// The types the body tests the argument with or casts it to, by their binary names; a type that
/// does not resolve is kept by its simple name after a `?`.
fn accepts(nodes: &[&SyntaxNode], parameter: &str, rejected: &[Span], written: &Written<'_>) -> Vec<String> {
    let mut found = BTreeSet::new();
    for node in nodes {
        let tested = match node.children.as_slice() {
            [tested, operator, pattern] if token(operator) == "instanceof" && is_name(tested, parameter) && !rejected.contains(&node.span) => Some(pattern),
            _ if is_cast_of(node, parameter) => strip(node).children.get(1),
            _ => None,
        };
        if let Some(tested) = tested {
            found.extend(self::nodes(tested).into_iter().filter(|n| n.kind == "classType").flat_map(|n| named(n, written)));
        }
    }
    found.remove(OBJECT);
    found.into_iter().collect()
}

/// The class a `classType` names. The parser reads the name of `x instanceof T t` as the last
/// segment of the type, so the name without it is asked too.
fn named(node: &SyntaxNode, written: &Written<'_>) -> Vec<String> {
    let segments = written.segments(node);
    let names: Vec<&str> = segments.iter().map(String::as_str).collect();
    let resolve = |names: &[&str]| written.scope.resolve(written.exists, names);
    let resolved = resolve(&names).or_else(|| names.split_last().and_then(|(_, rest)| resolve(rest)));
    match resolved {
        Some(found) => vec![found],
        None => segments.iter().map(|segment| format!("?{segment}")).collect(),
    }
}

/// The names that stand for the argument: locals initialised with a cast of it, and the bindings
/// of an `instanceof` test of it.
fn aliases(nodes: &[&SyntaxNode], parameter: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for node in nodes {
        for triple in node.children.windows(THREE) {
            let value = child(&triple[2], "expression").unwrap_or(&triple[2]);
            if token(&triple[1]) == "=" && is_cast_of(value, parameter) {
                found.insert(text(&triple[0]));
            }
        }
        if let [tested, operator, pattern] = node.children.as_slice()
            && token(operator) == "instanceof"
            && is_name(tested, parameter)
        {
            found.extend(bindings(pattern));
        }
    }
    found
}

/// The names an `instanceof` pattern declares. The parser reads the name of `x instanceof T t` as
/// a second type identifier of the type.
fn bindings(pattern: &SyntaxNode) -> Vec<String> {
    let all = nodes(pattern);
    let declared = all.iter().filter(|n| n.kind == "variableDeclaratorId").map(|n| text(n));
    let written = all.iter().filter(|n| n.kind == "classType").filter_map(|n| match n.children.as_slice() {
        [.., before, last] if last.kind == "typeIdentifier" && matches!(before.kind.as_str(), "typeIdentifier" | "typeArguments") => Some(text(last)),
        _ => None,
    });
    declared.chain(written).collect()
}

/// The methods without parameters `body` calls on `this` or on a name that stands for `parameter`.
fn called(body: &SyntaxNode, parameter: &str) -> Vec<String> {
    let nodes = nodes(body);
    let aliases = aliases(&nodes, parameter);
    let on_self = |r: &SyntaxNode| is_keyword(r, "this") || is_cast_of(r, parameter) || aliases.iter().chain([&parameter.to_owned()]).any(|a| is_name(r, a));
    nodes
        .iter()
        .filter(|n| n.kind == "expression")
        .filter_map(|n| call(n))
        .filter(|c| c.arguments.is_empty() && c.receiver.is_none_or(on_self))
        .map(|c| c.name)
        .collect()
}

/// The accessors the body calls, and those they call in turn on `this`.
fn accessors<'a>(body: &'a SyntaxNode, parameter: &str, body_of: &dyn Fn(&str) -> Option<&'a SyntaxNode>) -> Vec<String> {
    let mut found = BTreeSet::new();
    let mut pending = called(body, parameter);
    while let Some(name) = pending.pop() {
        if found.insert(name.clone()) {
            pending.extend(body_of(&name).map(|next| called(next, "")).unwrap_or_default());
        }
    }
    found.into_iter().collect()
}
