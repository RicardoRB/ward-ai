//! The check of a boolean parameter that only picks a branch and that callers pass as a literal.

use super::flag_callers::{Calls, literal_positions};
use super::tree::{child, children_of, words};
use crate::domain::checks::project::facts::{FileFacts, Flag};
use crate::domain::checks::project::over_facts::{FactsCheck, OverFacts};
use std::collections::{BTreeMap, BTreeSet};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::{ProjectFiles, ProjectMatch};

pub(super) const EXPRESSION: &str = "singleExpression";
/// The external name of the value of `export =`.
pub(super) const EQUALS: &str = "=";
pub(super) const DEFAULT: &str = "default";

/// Reports the one boolean parameter of a visible function or method when the body only tests it
/// (the condition of an `if` or `?:`, with any `!`) and a call passes `true` or `false` for it, in
/// the same file or in a file that imports it (`flag_callers`). Visible is an exported function or
/// a method that is not private; a function with two or more boolean parameters is the business of
/// `boolean-flag-parameters`.
#[derive(Debug, Clone)]
pub struct FlagParameterCheck {
    message: String,
}

impl FlagParameterCheck {
    /// The check; `{value}` of the message is the name of the parameter.
    #[must_use]
    pub const fn new(message: String) -> OverFacts<Self> {
        OverFacts(Self { message })
    }
}

/// A function or method the check looks at.
struct Candidate<'a> {
    /// The name the file calls it by; empty for the unnamed value of an export.
    name: String,
    method: bool,
    /// The names other files import: its own, or those of its class for a method.
    exports: Vec<String>,
    parameters: Vec<&'a SyntaxNode>,
    body: &'a SyntaxNode,
}

/// A parameter: its name, the leaf that spells it, its annotation and its default value.
struct Parameter<'a> {
    name: Option<&'a SyntaxNode>,
    annotation: Option<Vec<&'a str>>,
    default: Option<Vec<&'a str>>,
}

fn parameter_of(node: &SyntaxNode) -> Parameter<'_> {
    let name_holder = child(node, "identifierOrPattern").or_else(|| child(node, "assignable"));
    let name = name_holder.and_then(|holder| {
        let found = leaves(holder);
        (found.len() == 1 && found[0].kind == "Identifier").then(|| found[0])
    });
    let annotation = child(node, "typeAnnotation").map(|annotation| words(annotation)[1..].to_vec());
    let default = child(node, "initializer").map(|initializer| words(initializer)[1..].to_vec());
    Parameter { name, annotation, default }
}

/// The parameter nodes of a signature, in order.
fn parameter_nodes(signature: &SyntaxNode) -> Vec<&SyntaxNode> {
    if let Some(list) = child(signature, "parameterList") {
        return children_of(list, "parameter").filter_map(|parameter| parameter.children.first()).collect();
    }
    child(signature, "formalParameterList").map_or_else(Vec::new, |list| children_of(list, "formalParameterArg").collect())
}

fn is_boolean(parameter: &Parameter<'_>) -> bool {
    let typed = parameter.annotation.as_ref().is_some_and(|annotation| annotation == &["boolean"]);
    let defaulted = parameter.default.as_ref().is_some_and(|default| matches!(default.as_slice(), ["true"] | ["false"]));
    match (&parameter.annotation, &parameter.default) {
        (Some(_), _) => typed,
        (None, Some(_)) => defaulted,
        (None, None) => false,
    }
}

/// The index and the name leaf of the one boolean parameter, none when there are several or none.
fn the_flag<'a>(parameters: &[&'a SyntaxNode]) -> Option<(usize, &'a SyntaxNode)> {
    let mut flags = parameters.iter().enumerate().filter(|(_, node)| is_boolean(&parameter_of(node)));
    let (index, node) = flags.next()?;
    if flags.next().is_some() {
        return None;
    }
    parameter_of(node).name.map(|name| (index, name))
}

fn function_candidate(function: &SyntaxNode) -> Option<Candidate<'_>> {
    let body = child(function, "functionBody")?;
    let signature = child(function, "callSignature")?;
    let name = child(function, "identifier").map(words)?.concat();
    Some(Candidate { name, method: false, exports: Vec::new(), parameters: parameter_nodes(signature), body })
}

/// The function an expression holds: a function or arrow, in parentheses, or the first argument of
/// a call that wraps it, such as `memo((compact: boolean) => ..)`.
fn wrapped_function(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    if let Some(value) = child(expression, "anonymousFunction") {
        return Some(value);
    }
    if let Some(arguments) = child(expression, "arguments").and_then(|arguments| child(arguments, "argumentList")) {
        return child(arguments, "argument").and_then(|first| child(first, EXPRESSION)).and_then(wrapped_function);
    }
    let parenthesized = child(expression, "'('")?;
    let inner = child(expression, "expressionSequence").and_then(|sequence| child(sequence, EXPRESSION));
    inner.filter(|_| std::ptr::eq(parenthesized, &expression.children[0])).and_then(wrapped_function)
}

/// The signature and body of the function `expression` holds, under the name `name`.
fn value_candidate(name: String, expression: &SyntaxNode) -> Option<Candidate<'_>> {
    let value = wrapped_function(expression)?;
    // a function expression without a name may keep its parts in the `anonymousFunction` itself
    let function = value.children.iter().find(|part| matches!(part.kind.as_str(), "functionDeclaration" | "arrowFunctionDeclaration")).unwrap_or(value);
    let signature = child(function, "callSignature").or_else(|| child(function, "arrowFunctionParameters")).unwrap_or(function);
    let body = child(function, "functionBody").or_else(|| child(function, "arrowFunctionBody"))?;
    Some(Candidate { name, method: false, exports: Vec::new(), parameters: parameter_nodes(signature), body })
}

/// `const name = (...) => ...` or `const name = function (...) {...}`, without a written type: an
/// annotation dictates the signature.
fn variable_candidate(declaration: &SyntaxNode) -> Option<Candidate<'_>> {
    if child(declaration, "typeAnnotation").is_some() {
        return None;
    }
    let name = child(declaration, "identifierOrKeyWord").map(words)?.concat();
    value_candidate(name, child(declaration, EXPRESSION)?)
}

fn method_candidate(member: &SyntaxNode) -> Option<Candidate<'_>> {
    let body = child(member, "functionBody")?;
    let signature = child(member, "callSignature")?;
    let base = child(member, "propertyMemberBase");
    let private = base.is_some_and(|base| children_of(base, "accessibilityModifier").any(|modifier| words(modifier) == ["private"]));
    let name = child(member, "propertyName")?;
    (!private).then(|| Candidate { name: words(name).concat(), method: true, exports: Vec::new(), parameters: parameter_nodes(signature), body })
}

/// The name under which a declaration with these ancestors is exported where it is written: its
/// statement is the one of an `export` element, or it is the declaration of an export statement.
fn exported_as(ancestors: &[&SyntaxNode], name: &str) -> Option<String> {
    let at = ancestors.iter().rposition(|node| matches!(node.kind.as_str(), "statement" | "declaration"))?;
    let owner = at.checked_sub(1).map(|owner| ancestors[owner])?;
    let exported = match ancestors[at].kind.as_str() {
        "statement" => owner.kind == "sourceElement" && child(owner, "'export'").is_some(),
        _ => owner.kind == "exportStatement",
    };
    let default = child(owner, "'default'").is_some();
    exported.then(|| if default { DEFAULT.to_owned() } else { name.to_owned() })
}

/// The local and external names the file exports apart from their declaration: `export { a, b as
/// c }` (not from another module), `export default a` and `export = a`.
fn exported_names(root: &SyntaxNode) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "exportStatement") {
        if let Some(block) = child(visit.node, "exportFromBlock").filter(|block| child(block, "importFrom").is_none()) {
            let items = child(block, "exportModuleItems").into_iter().flat_map(|items| children_of(items, "exportAliasName"));
            found.extend(items.filter_map(alias));
        } else if let Some(external) = value_export(visit.node) {
            found.extend(child(visit.node, EXPRESSION).map(|value| (words(value).concat(), external.to_owned())));
        }
    }
    found
}

/// The name before and after `as` of one item of an export list.
pub(super) fn alias(item: &SyntaxNode) -> Option<(String, String)> {
    let names = words(item);
    Some(((*names.iter().find(|name| **name != "type")?).to_owned(), (*names.last()?).to_owned()))
}

/// The external name of the value a `export default` or `export =` statement exports.
fn value_export(statement: &SyntaxNode) -> Option<&'static str> {
    if child(statement, "'default'").is_some() {
        return Some(DEFAULT);
    }
    child(statement, "'='").map(|_| EQUALS)
}

/// The unnamed functions that `export default` and `export =` export.
fn exported_values(root: &SyntaxNode) -> impl Iterator<Item = Candidate<'_>> {
    visits(root, &|kind| kind == "exportStatement").into_iter().filter_map(|visit| {
        let external = value_export(visit.node)?;
        let mut candidate = value_candidate(String::new(), child(visit.node, EXPRESSION)?)?;
        candidate.exports.push(external.to_owned());
        Some(candidate)
    })
}

/// The external names of a declaration called `name` in the file.
fn external_names(name: &str, ancestors: &[&SyntaxNode], named: &[(String, String)]) -> Vec<String> {
    let top_level = !ancestors.iter().any(|node| node.kind == "functionBody");
    let listed = named.iter().filter(|(local, _)| top_level && local == name).map(|(_, external)| external.clone());
    exported_as(ancestors, name).into_iter().chain(listed).collect()
}

/// The external names of the class that holds a member with these ancestors.
fn class_names(ancestors: &[&SyntaxNode], named: &[(String, String)]) -> Vec<String> {
    let Some(at) = ancestors.iter().rposition(|node| node.kind == "classDeclaration") else { return Vec::new() };
    let name = child(ancestors[at], "identifier").map(words).unwrap_or_default().concat();
    external_names(&name, &ancestors[..at], named)
}

/// The exported functions of the file, declared or held in a variable, and the methods of every
/// class that are not private.
fn candidates(root: &SyntaxNode) -> Vec<Candidate<'_>> {
    let named = exported_names(root);
    let mut found: Vec<Candidate<'_>> = exported_values(root).collect();
    for visit in visits(root, &|kind| matches!(kind, "functionDeclaration" | "variableDeclaration" | "classElement")) {
        if visit.node.kind == "classElement" {
            let method = child(visit.node, "propertyMemberDeclaration").and_then(method_candidate);
            found.extend(method.map(|method| Candidate { exports: class_names(&visit.ancestors, &named), ..method }));
            continue;
        }
        let candidate = match visit.node.kind.as_str() {
            "variableDeclaration" => variable_candidate(visit.node),
            _ => function_candidate(visit.node),
        };
        let exported = candidate.map(|candidate| Candidate { exports: external_names(&candidate.name, &visit.ancestors, &named), ..candidate });
        found.extend(exported.filter(|candidate| !candidate.exports.is_empty()));
    }
    found
}

/// Parts of `test ? then : otherwise`: three operands and two operators.
const CONDITIONAL_PARTS: usize = 5;

/// Whether `expression`, a `singleExpression` holding one identifier, is a whole test: the
/// condition of an `if` or of `?:`, or the operand of a `!` that is such a test. `ancestors` are
/// the nodes above it, root first.
fn is_test(expression: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some((parent, above)) = ancestors.split_last() else { return false };
    match parent.kind.as_str() {
        EXPRESSION => {
            let negated = parent.children.len() == 2 && parent.children[0].kind == "'!'";
            let condition = parent.children.len() == CONDITIONAL_PARTS
                && parent.children[1].kind == "'?'"
                && std::ptr::eq(&parent.children[0], expression);
            condition || (negated && is_test(parent, above))
        }
        "expressionSequence" => {
            parent.children.len() == 1 && above.last().is_some_and(|owner| owner.kind == "ifStatement")
        }
        _ => false,
    }
}

/// How the identifiers spelled `name` below `node` are used: `Some(true)` when every one is a
/// whole test, `Some(false)` when one is not, `None` when there is none. `ancestors` are the
/// nodes above `node`, root first.
fn only_tested<'a>(node: &'a SyntaxNode, name: &str, ancestors: &mut Vec<&'a SyntaxNode>) -> Option<bool> {
    if node.kind == "Identifier" {
        return (leaf_text(node) == name).then(|| tested_here(ancestors));
    }
    ancestors.push(node);
    let uses: Vec<bool> = node.children.iter().filter_map(|part| only_tested(part, name, ancestors)).collect();
    ancestors.pop();
    (!uses.is_empty()).then(|| uses.iter().all(|tested| *tested))
}

/// Whether the identifier below `ancestors`, `singleExpression > identifierName > identifier`,
/// is a whole test.
fn tested_here(ancestors: &[&SyntaxNode]) -> bool {
    let [rest @ .., expression, name, identifier] = ancestors else { return false };
    let shaped = identifier.kind == "identifier"
        && name.kind == "identifierName"
        && expression.kind == EXPRESSION
        && expression.children.len() == 1;
    shaped && is_test(expression, rest)
}

/// The positions at which the calls of the file pass a literal, by the name called and whether
/// the call is dotted.
fn calls_here(root: &SyntaxNode) -> BTreeMap<(String, bool), BTreeSet<usize>> {
    let mut found: BTreeMap<(String, bool), BTreeSet<usize>> = BTreeMap::new();
    for visit in visits(root, &|kind| kind == EXPRESSION) {
        let Some(callee) = visit.node.children.first().filter(|node| node.kind == EXPRESSION) else { continue };
        let positions = literal_positions(visit.node);
        if positions.is_empty() {
            continue;
        }
        let dotted = callee.children.iter().any(|part| matches!(part.kind.as_str(), "'.'" | "'?.'"));
        let names = ["identifierName", "identifier"].into_iter().filter_map(|kind| child(callee, kind)).map(words);
        for name in names {
            if let [name] = name.as_slice() {
                found.entry(((*name).to_owned(), dotted)).or_default().extend(&positions);
            }
        }
    }
    found
}

/// The names of the signatures in the file that have no body: overloads, abstract methods and
/// ambient declarations.
fn bodiless_names(root: &SyntaxNode) -> Vec<String> {
    visits(root, &|kind| matches!(kind, "functionDeclaration" | "propertyMemberDeclaration"))
        .into_iter()
        .filter(|visit| child(visit.node, "functionBody").is_none())
        .filter_map(|visit| child(visit.node, "identifier").or_else(|| child(visit.node, "propertyName")).map(|name| words(name).concat()))
        .collect()
}

/// The flag of a candidate whose one boolean parameter only picks a branch, when a call of its
/// file passes a literal for it or other files can import it.
fn flag(candidate: &Candidate<'_>, here: &BTreeMap<(String, bool), BTreeSet<usize>>) -> Option<Flag> {
    let (index, name) = the_flag(&candidate.parameters)?;
    let mut ancestors = Vec::new();
    if only_tested(candidate.body, leaf_text(name), &mut ancestors) != Some(true) {
        return None;
    }
    let called = here.get(&(candidate.name.clone(), candidate.method)).is_some_and(|positions| positions.contains(&index));
    (called || !candidate.exports.is_empty()).then(|| Flag {
        name: leaf_text(name).to_owned(),
        span: name.span,
        index,
        exports: candidate.exports.clone(),
        method: candidate.method.then(|| candidate.name.clone()),
        here: called,
    })
}

/// The boolean parameters of the file that a call may flag.
pub(crate) fn flags(root: &SyntaxNode) -> Vec<Flag> {
    let found = candidates(root);
    if found.is_empty() {
        return Vec::new();
    }
    let without_body = bodiless_names(root);
    let here = calls_here(root);
    found
        .iter()
        .filter(|candidate| !without_body.contains(&candidate.name))
        .filter_map(|candidate| flag(candidate, &here))
        .collect()
}

impl FactsCheck for FlagParameterCheck {
    fn join_facts(&self, facts: &BTreeMap<String, FileFacts>, files: &ProjectFiles) -> Vec<ProjectMatch> {
        let calls = Calls::of(facts, files);
        let flagged = facts.iter().flat_map(|(path, file)| {
            file.flags
                .iter()
                .filter(|flag| flag.here || calls.pass_literal(path, &flag.exports, flag.method.as_deref(), flag.index))
                .map(move |flag| (path, flag))
        });
        flagged
            .map(|(path, flag)| ProjectMatch { path: path.clone(), span: Some(flag.span), message: self.message.replace("{value}", &flag.name) })
            .collect()
    }
}
