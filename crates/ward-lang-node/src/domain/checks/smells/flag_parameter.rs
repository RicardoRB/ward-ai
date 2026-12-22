//! The check of a boolean parameter that only picks a branch and that callers pass as a literal.

use super::tree::{child, children_of, words};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";

/// Reports the one boolean parameter of a visible function or method when the body only tests it
/// (the condition of an `if` or `?:`, with any `!`) and a call in the same file passes `true` or
/// `false` for it. Visible is an exported function or a method that is not private; a function
/// with two or more boolean parameters is the business of `boolean-flag-parameters`.
#[derive(Debug, Clone)]
pub struct FlagParameterCheck {
    message: String,
}

impl FlagParameterCheck {
    /// The check; `{value}` of the message is the name of the parameter.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// A function or method the check looks at.
struct Candidate<'a> {
    name: String,
    method: bool,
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
    Some(Candidate { name, method: false, parameters: parameter_nodes(signature), body })
}

/// `const name = (...) => ...` or `const name = function (...) {...}`, without a written type: an
/// annotation dictates the signature.
fn variable_candidate(declaration: &SyntaxNode) -> Option<Candidate<'_>> {
    if child(declaration, "typeAnnotation").is_some() {
        return None;
    }
    let value = child(declaration, EXPRESSION).and_then(|value| child(value, "anonymousFunction"))?;
    // a function expression without a name may keep its parts in the `anonymousFunction` itself
    let function = value.children.iter().find(|part| matches!(part.kind.as_str(), "functionDeclaration" | "arrowFunctionDeclaration")).unwrap_or(value);
    let signature = child(function, "callSignature").or_else(|| child(function, "arrowFunctionParameters")).unwrap_or(function);
    let body = child(function, "functionBody").or_else(|| child(function, "arrowFunctionBody"))?;
    let name = child(declaration, "identifierOrKeyWord").map(words)?.concat();
    Some(Candidate { name, method: false, parameters: parameter_nodes(signature), body })
}

fn method_candidate(member: &SyntaxNode) -> Option<Candidate<'_>> {
    let body = child(member, "functionBody")?;
    let signature = child(member, "callSignature")?;
    let base = child(member, "propertyMemberBase");
    let private = base.is_some_and(|base| children_of(base, "accessibilityModifier").any(|modifier| words(modifier) == ["private"]));
    let name = child(member, "propertyName")?;
    (!private).then(|| Candidate { name: words(name).concat(), method: true, parameters: parameter_nodes(signature), body })
}

/// Whether a declaration with these ancestors is exported where it is written: its statement is
/// the one of an `export` element, or it is the declaration of an export statement.
fn is_exported(ancestors: &[&SyntaxNode]) -> bool {
    let Some(at) = ancestors.iter().rposition(|node| matches!(node.kind.as_str(), "statement" | "declaration")) else { return false };
    let Some(owner) = at.checked_sub(1).map(|owner| ancestors[owner]) else { return false };
    match ancestors[at].kind.as_str() {
        "statement" => owner.kind == "sourceElement" && child(owner, "'export'").is_some(),
        _ => owner.kind == "exportStatement",
    }
}

/// The names the file exports apart from their declaration: `export { a, b as c }` (not from
/// another module) and `export default a`.
fn exported_names(root: &SyntaxNode) -> Vec<String> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "exportStatement") {
        if let Some(block) = child(visit.node, "exportFromBlock").filter(|block| child(block, "importFrom").is_none()) {
            let aliases = child(block, "exportModuleItems").into_iter().flat_map(|items| children_of(items, "exportAliasName"));
            found.extend(aliases.filter_map(|alias| child(alias, "moduleExportName").map(|name| words(name).concat())));
        } else if child(visit.node, "'default'").is_some() {
            found.extend(child(visit.node, EXPRESSION).map(|value| words(value).concat()));
        }
    }
    found
}

/// The exported functions of the file, declared or held in a variable, and the methods of every
/// class that are not private.
fn candidates(root: &SyntaxNode) -> Vec<Candidate<'_>> {
    let named = exported_names(root);
    let mut found = Vec::new();
    for visit in visits(root, &|kind| matches!(kind, "functionDeclaration" | "variableDeclaration" | "classElement")) {
        if visit.node.kind == "classElement" {
            found.extend(child(visit.node, "propertyMemberDeclaration").and_then(method_candidate));
            continue;
        }
        let top_level = !visit.ancestors.iter().any(|node| node.kind == "functionBody");
        let candidate = match visit.node.kind.as_str() {
            "variableDeclaration" => variable_candidate(visit.node),
            _ => function_candidate(visit.node),
        };
        found.extend(candidate.filter(|candidate| is_exported(&visit.ancestors) || (top_level && named.contains(&candidate.name))));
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

/// Whether a call of the candidate passes a literal `true` or `false` at `index`.
fn passes_literal(call: &SyntaxNode, candidate: &Candidate<'_>, index: usize) -> bool {
    let Some(callee) = call.children.first().filter(|node| node.kind == EXPRESSION) else { return false };
    let Some(arguments) = child(call, "arguments").and_then(|arguments| child(arguments, "argumentList")) else { return false };
    let named = child(callee, "identifierName").is_some_and(|name| words(name) == [candidate.name.as_str()]);
    let dotted = callee.children.iter().any(|part| matches!(part.kind.as_str(), "'.'" | "'?.'"));
    if !named || dotted != candidate.method {
        return false;
    }
    let list: Vec<&SyntaxNode> = children_of(arguments, "argument").collect();
    let spread = list.iter().take(index + 1).any(|argument| words(argument).first() == Some(&"..."));
    !spread && list.get(index).is_some_and(|argument| matches!(words(argument).as_slice(), ["true"] | ["false"]))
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

fn is_flag_of_candidate(root: &SyntaxNode, candidate: &Candidate<'_>, flag: (usize, &SyntaxNode)) -> bool {
    let name = leaf_text(flag.1);
    let mut ancestors = Vec::new();
    if only_tested(candidate.body, name, &mut ancestors) != Some(true) {
        return false;
    }
    visits(root, &|kind| kind == EXPRESSION).iter().any(|visit| passes_literal(visit.node, candidate, flag.0))
}

impl RuleCheck for FlagParameterCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let without_body = bodiless_names(root);
        candidates(root)
            .into_iter()
            .filter(|candidate| !without_body.contains(&candidate.name))
            .filter_map(|candidate| {
                let flag = the_flag(&candidate.parameters)?;
                is_flag_of_candidate(root, &candidate, flag).then(|| {
                    let name = flag.1;
                    RuleMatch::at(name.span, self.message.replace("{value}", leaf_text(name)))
                })
            })
            .collect()
    }
}
