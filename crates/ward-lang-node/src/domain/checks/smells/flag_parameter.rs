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

fn method_candidate(member: &SyntaxNode) -> Option<Candidate<'_>> {
    let body = child(member, "functionBody")?;
    let signature = child(member, "callSignature")?;
    let base = child(member, "propertyMemberBase");
    let private = base.is_some_and(|base| children_of(base, "accessibilityModifier").any(|modifier| words(modifier) == ["private"]));
    let name = child(member, "propertyName")?;
    (!private).then(|| Candidate { name: words(name).concat(), method: true, parameters: parameter_nodes(signature), body })
}

/// Whether a declaration with these ancestors is exported: its statement is the one of an
/// `export` element, or it is the declaration of an export statement.
fn is_exported(ancestors: &[&SyntaxNode]) -> bool {
    let [.., owner, wrapper] = ancestors else { return false };
    match wrapper.kind.as_str() {
        "statement" => owner.kind == "sourceElement" && child(owner, "'export'").is_some(),
        "declaration" => owner.kind == "exportStatement",
        _ => false,
    }
}

/// The exported functions of the file and the methods of every class that are not private.
fn candidates(root: &SyntaxNode) -> Vec<Candidate<'_>> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| matches!(kind, "functionDeclaration" | "classElement")) {
        if visit.node.kind == "classElement" {
            found.extend(child(visit.node, "propertyMemberDeclaration").and_then(method_candidate));
        } else if is_exported(&visit.ancestors) {
            found.extend(function_candidate(visit.node));
        }
    }
    found
}

/// Whether `expression`, a `singleExpression` holding one identifier, is a whole test: the
/// condition of an `if` or of `?:`, or the operand of a `!` that is such a test. `ancestors` are
/// the nodes above it, root first.
fn is_test(expression: &SyntaxNode, ancestors: &[&SyntaxNode]) -> bool {
    let Some((parent, above)) = ancestors.split_last() else { return false };
    match parent.kind.as_str() {
        EXPRESSION => {
            let negated = parent.children.len() == 2 && parent.children[0].kind == "'!'";
            let condition = parent.children.len() == 5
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::checks::smells::tree::fixtures::parsed;

    fn flags(text: &str) -> Vec<(usize, usize)> {
        let (unit, tree) = parsed("a.ts", text);
        FlagParameterCheck::new("{value}".to_owned()).matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| (span.start_line(), span.start_column())).collect()
    }

    const TESTED: &str = "export function f(a: string, on: boolean) { if (on) { return a; } return ''; }\n";

    #[test]
    fn a_tested_flag_that_a_call_passes_as_a_literal_is_reported() {
        assert_eq!(flags(&format!("{TESTED}f('x', true);")), vec![(1, 30)]);
    }

    #[test]
    fn a_flag_that_no_call_in_the_file_passes_as_a_literal_is_left_alone() {
        assert!(flags(&format!("{TESTED}f('x', other);")).is_empty());
        assert!(flags(&format!("{TESTED}f(true, 'x');")).is_empty());
    }

    #[test]
    fn a_function_that_is_not_exported_is_left_alone() {
        assert!(flags("function f(on: boolean) { if (on) { go(); } }\nf(true);").is_empty());
    }

    #[test]
    fn a_flag_that_is_used_for_more_than_a_test_is_left_alone() {
        for body in ["return on;", "go(on);", "if (on && x) { go(); }", "if (on === true) { go(); }", "on = false; if (on) { go(); }", "while (on) { go(); }"] {
            let text = format!("export function f(on: boolean) {{ {body} }}\nf(true);");
            assert!(flags(&text).is_empty(), "{body}");
        }
    }

    #[test]
    fn a_negated_flag_and_a_conditional_expression_are_tests() {
        for body in ["if (!on) { go(); }", "if (!!on) { go(); }", "return on ? 1 : 2;"] {
            let text = format!("export function f(on: boolean) {{ {body} }}\nf(true);");
            assert_eq!(flags(&text).len(), 1, "{body}");
        }
    }

    #[test]
    fn a_flag_with_a_default_value_and_no_annotation_is_a_flag() {
        assert_eq!(flags("export function f(on = false) { if (on) { go(); } }\nf(true);").len(), 1);
    }

    #[test]
    fn two_boolean_parameters_are_left_to_the_other_rule() {
        assert!(flags("export function f(a: boolean, b: boolean) { if (a) { go(b); } }\nf(true, false);").is_empty());
    }

    #[test]
    fn a_private_method_is_left_alone_and_a_called_method_is_reported() {
        let text = "class A { private p(on: boolean) { if (on) { go(); } } q(on: boolean) { if (on) { go(); } } run() { this.p(true); this.q(false); } }";
        assert_eq!(flags(text), vec![(1, 58)]);
    }

    #[test]
    fn overloads_setters_and_constructors_are_left_alone() {
        let text = "export class A { constructor(on: boolean) { if (on) { go(); } } set s(on: boolean) { if (on) { go(); } } m(on: boolean): void; m(on: boolean) { if (on) { go(); } } }\nnew A(true); a.s = true; a.m(true);";
        assert!(flags(text).is_empty());
    }
}
