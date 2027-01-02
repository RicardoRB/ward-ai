//! The potential-bug and style checks that read the tree alone: a null check turned into `let`, a
//! repeated operand of `||` and `&&`, a null check of a mutable property, an `else` that an
//! exhaustive `when` makes unreachable, and a raw string whose indentation contradicts itself.
use super::{ATOMIC, OPERATION, POSTFIX, child, nodes};
use crate::domain::checks::kotlin::source_tokens::expression;
use crate::domain::checks::finder_checks::Hit;
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};

const BODY: &str = "controlStructureBody";
const NULL: &str = "null";
const IDENTIFIER: &str = "simpleIdentifier";

/// The name `n` of a condition `n != null` (or `n == null` for `equal`), from its joined text.
fn null_test(condition: &SyntaxNode, equal: bool) -> Option<String> {
    let written = text(condition);
    let name = written.strip_suffix(if equal { "==null" } else { "!=null" })?;
    let word = !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_alphanumeric() || c == '_');
    word.then(|| name.to_owned())
}

/// `if (x != null) { ... } else null` and `if (x == null) null else y`, both `x?.let { ... }`.
pub fn use_let(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    nodes(root, "ifExpression")
        .into_iter()
        .filter(|node| {
            let parts = node.children.as_slice();
            let [_, _, condition, _, then, ..] = parts else { return false };
            let otherwise = parts.iter().skip_while(|part| part.kind != "'else'").nth(1);
            let (Some(otherwise), true) = (otherwise, then.kind == BODY) else { return false };
            (null_test(condition, false).is_some() && text(otherwise) == NULL) || (null_test(condition, true).is_some() && text(then) == NULL)
        })
        .map(|node| Hit::at(node.span))
        .collect()
}

/// A repeated operand of one `||` or `&&` chain, when the operand is a plain name, a member chain
/// or a literal with an optional `!`, so that repeating it cannot have a side effect.
pub fn repeated_operand(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for chain in nodes(root, "disjunction").into_iter().chain(nodes(root, "conjunction")) {
        let mut seen = BTreeSet::new();
        for operand in chain.children.iter().filter(|part| !part.kind.starts_with('\'')) {
            let written = text(operand);
            let plain = written.trim_start_matches('!');
            let simple = !plain.is_empty() && plain.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.');
            if simple && !seen.insert(written) {
                found.push(Hit::at(operand.span));
            }
        }
    }
    found
}

/// The nullable `var` properties of a class: constructor `var` parameters and `var` members.
fn mutable_properties(class: &SyntaxNode) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for node in nodes(class, "classParameter") {
        if node.children.iter().any(|part| part.kind == "'var'") && let Some(name) = child(node, IDENTIFIER) {
            names.insert(text(name));
        }
    }
    for node in nodes(class, "propertyDeclaration") {
        if node.children.iter().any(|part| part.kind == "'var'") && let Some(name) = nodes(node, IDENTIFIER).first() {
            names.insert(text(name));
        }
    }
    names
}

/// The names a function declares itself, which shadow a property of the class.
fn local_names(function: &SyntaxNode) -> BTreeSet<String> {
    let parameters = nodes(function, "parameter").into_iter().filter_map(|parameter| child(parameter, IDENTIFIER));
    let locals = nodes(function, "variableDeclaration").into_iter().filter_map(|declaration| child(declaration, IDENTIFIER));
    parameters.chain(locals).map(text).collect()
}

fn asserts_not_null(body: &SyntaxNode, name: &str) -> bool {
    nodes(body, POSTFIX).into_iter().any(|post| {
        post.children.windows(2).any(|pair| pair[0].kind == ATOMIC && text(&pair[0]) == name && pair[1].kind == OPERATION && text(&pair[1]) == "!!")
    })
}

/// `if (p != null)` on a mutable property `p` of the class whose body then asserts `p!!`: another
/// thread can set `p` to null between the check and the assertion.
pub fn null_check_on_mutable_property(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let mut found = Vec::new();
    for class in nodes(root, "classDeclaration") {
        let properties = mutable_properties(class);
        for function in nodes(class, "functionDeclaration") {
            let shadowed = local_names(function);
            for branch in nodes(function, "ifExpression") {
                let [_, _, condition, _, then, ..] = branch.children.as_slice() else { continue };
                let Some(name) = null_test(condition, false) else { continue };
                if properties.contains(&name) && !shadowed.contains(&name) && asserts_not_null(then, &name) {
                    found.push(Hit::with(condition.span, name));
                }
            }
        }
    }
    found
}

/// The entries of each enum class declared in the file, by class name.
fn enums(root: &SyntaxNode) -> BTreeMap<String, BTreeSet<String>> {
    nodes(root, "classDeclaration")
        .into_iter()
        .filter(|class| nodes(class, "classModifier").iter().any(|modifier| text(modifier) == "enum"))
        .filter_map(|class| {
            let name = text(child(class, IDENTIFIER)?);
            let entries = nodes(class, "enumEntry").into_iter().filter_map(|entry| child(entry, IDENTIFIER)).map(text).collect();
            Some((name, entries))
        })
        .collect()
}

/// A `when` with an `else` whose other conditions are `Enum.ENTRY` for every entry of an enum
/// declared in the file, or both `true` and `false`: the `else` can never run, and it hides the
/// entry a later change adds.
pub fn redundant_else_in_when(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    let declared = enums(root);
    nodes(root, "whenExpression")
        .into_iter()
        .filter(|when| when.children.get(1).is_some_and(|open| open.kind == "'('"))
        .filter_map(|when| {
            let entries = nodes(when, "whenEntry");
            let otherwise = entries.iter().find(|entry| entry.children.first().is_some_and(|first| first.kind == "'else'"))?;
            let conditions: Vec<String> = entries.iter().flat_map(|entry| entry.children.iter()).filter(|part| part.kind == "whenCondition").map(text).collect();
            covers_subject(&conditions, &declared).then(|| Hit::at(otherwise.span))
        })
        .collect()
}

fn covers_subject(conditions: &[String], declared: &BTreeMap<String, BTreeSet<String>>) -> bool {
    let set: BTreeSet<&str> = conditions.iter().map(String::as_str).collect();
    if set == BTreeSet::from(["true", "false"]) {
        return true;
    }
    let qualified: Vec<(&str, &str)> = conditions.iter().filter_map(|condition| condition.split_once('.')).collect();
    let Some((owner, _)) = qualified.first() else { return false };
    let Some(entries) = declared.get(*owner) else { return false };
    let named: BTreeSet<&str> = qualified.iter().filter(|(own, _)| own == owner).map(|(_, entry)| *entry).collect();
    qualified.len() == conditions.len() && named.len() == entries.len() && entries.iter().all(|entry| named.contains(entry.as_str()))
}

/// `"""..."""` trimmed with `trimIndent()` whose content lines mix tabs and spaces to indent, or
/// whose closing quotes sit on their own line further right than a content line.
pub fn raw_string_indentation(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    nodes(root, POSTFIX)
        .into_iter()
        .filter_map(|post| {
            let [literal, operation] = post.children.as_slice() else { return None };
            let raw = expression(literal, "multiLineStringLiteral")?;
            (text(operation) == ".trimIndent()" && inconsistent(raw)).then(|| Hit::at(raw.span))
        })
        .collect()
}

fn inconsistent(raw: &SyntaxNode) -> bool {
    let content: String = raw.children.iter().filter(|part| part.kind == "multiLineStringContent").map(text).collect();
    let mut lines: Vec<&str> = content.split('\n').collect();
    let Some(closing) = lines.pop() else { return false };
    if lines.len() < 2 || !lines[0].is_empty() || !closing.chars().all(char::is_whitespace) {
        return false;
    }
    let indents: Vec<&str> = lines[1..].iter().filter(|line| !line.trim().is_empty()).map(|line| &line[..line.len() - line.trim_start().len()]).collect();
    let mixed = indents.iter().any(|indent| indent.contains('\t') && indent.contains(' ')) || (indents.iter().any(|i| i.contains('\t')) && indents.iter().any(|i| i.contains(' ')));
    mixed || indents.iter().any(|indent| indent.len() < closing.len())
}

/// The name `p` that a leading statement of a function fails on when it is null: `requireNotNull(p)`,
/// `checkNotNull(p)`, `p!!` (alone, in a chain, or as the value of a `val`), or `if (p == null) throw`.
fn asserted_name(statement: &SyntaxNode) -> Option<String> {
    if let Some(branch) = nodes(statement, "ifExpression").first().filter(|_| expression(statement, "ifExpression").is_some()) {
        let [_, _, condition, _, then] = branch.children.as_slice() else { return None };
        return (then.kind == BODY && text(then).starts_with("throw")).then(|| null_test(condition, true)).flatten();
    }
    let value = expression(statement, POSTFIX).or_else(|| nodes(statement, "propertyDeclaration").first().and_then(|declaration| child(declaration, "expression")).and_then(|value| expression(value, POSTFIX)))?;
    asserted_by_postfix(value)
}

fn asserted_by_postfix(post: &SyntaxNode) -> Option<String> {
    let [head, operation, ..] = post.children.as_slice() else { return None };
    if head.kind != ATOMIC || head.children.len() != 1 || head.children[0].kind != IDENTIFIER {
        return None;
    }
    let name = text(head);
    if text(operation) == "!!" {
        return Some(name);
    }
    let guard = matches!(name.as_str(), "requireNotNull" | "checkNotNull") && operation.kind == OPERATION;
    let argument = nodes(operation, "valueArgument").into_iter().next()?;
    let target = expression(argument, ATOMIC).filter(|atomic| atomic.children.len() == 1 && atomic.children[0].kind == IDENTIFIER)?;
    guard.then(|| text(target))
}

/// The nullable parameters of a function, by name, with the span of each.
fn nullable_parameters(function: &SyntaxNode) -> Vec<(String, ward_analysis_api::domain::ir::Span)> {
    let Some(list) = child(function, "functionValueParameters") else { return Vec::new() };
    list.children
        .iter()
        .filter(|part| part.kind == "functionValueParameter" && !part.children.iter().any(|c| c.kind == "'='"))
        .filter_map(|part| {
            let parameter = child(part, "parameter")?;
            let nullable = child(parameter, "type").is_some_and(|ty| child(ty, "nullableType").is_some());
            nullable.then(|| Some((text(child(parameter, IDENTIFIER)?), parameter.span))).flatten()
        })
        .collect()
}

/// Whether a function may be overridden, or is one that a supertype or platform fixes.
fn is_fixed_signature(function: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let modifiers = child(function, "functionModifierList").map(text).unwrap_or_default();
    let word = |name: &str| modifiers.contains(name);
    let in_interface = ancestors.iter().rev().find(|a| a.kind == "classDeclaration").is_some_and(|class| class.children.iter().any(|part| part.kind == "'interface'"));
    word("override") || word("open") || word("abstract") || word("external") || word("actual") || word("expect") || in_interface
}

/// The names asserted non-null by the leading statements of the body, or by an expression body
/// that starts with `p!!`. The scan stops at the first statement that is not such an assertion, so
/// an assertion below a branch or an early return is not read.
fn leading_assertions(function: &SyntaxNode) -> Vec<String> {
    let Some(body) = child(function, "functionBody") else { return Vec::new() };
    if let Some(value) = child(body, "expression") {
        return expression(value, POSTFIX).and_then(asserted_by_postfix).into_iter().collect();
    }
    let Some(statements) = child(body, "block").and_then(|block| child(block, "statements")) else { return Vec::new() };
    statements.children.iter().filter(|part| part.kind == "statement").map_while(asserted_name).collect()
}

/// A nullable parameter that the function's leading statements fail on when it is null: the type
/// promises more than the function accepts, so a caller learns at run time what a non-null type
/// would tell at compile time. Overridable functions and parameters with a default are skipped.
pub fn can_be_non_nullable(root: &SyntaxNode, _unit: &SourceUnit) -> Vec<Hit> {
    visits(root, &|kind| kind == "functionDeclaration")
        .into_iter()
        .filter(|visit| !is_fixed_signature(visit.node, &visit.ancestors))
        .flat_map(|visit| {
            let asserted = leading_assertions(visit.node);
            nullable_parameters(visit.node).into_iter().filter(move |(name, _)| asserted.contains(name)).map(|(name, span)| Hit::with(span, name))
        })
        .collect()
}
