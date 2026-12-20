//! The check of a `.catch(handler)` whose handler drops the rejection and returns a constant.

use super::tree::{child, children_of, holds_comment, statements, words};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";

/// Reports `<expr>.catch(handler)` when the handler is a function that never reads its error and
/// only yields a constant, so a failed promise turns into a value that looks like success. A
/// handler that holds a comment is left alone: the comment explains the choice.
#[derive(Debug, Clone)]
pub struct SwallowedRejectionCheck {
    message: String,
}

impl SwallowedRejectionCheck {
    /// The check with its message.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

/// The name of the property a call reads its callee from, with the node of that name.
fn called_property(call: &SyntaxNode) -> Option<&SyntaxNode> {
    child(call, "arguments")?;
    let callee = call.children.first().filter(|node| node.kind == EXPRESSION)?;
    let member = callee.children.iter().rev().find(|node| node.kind == "identifierName")?;
    let dotted = callee.children.iter().any(|node| matches!(node.kind.as_str(), "'.'" | "'?.'"));
    (dotted && words(member) == ["catch"]).then_some(member)
}

/// The only argument of a call, when it is a plain expression. TypeScript wraps the arguments in
/// an `argumentList`; JavaScript lists them in `arguments`.
fn only_argument(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let arguments = child(call, "arguments")?;
    let list = child(arguments, "argumentList").unwrap_or(arguments);
    let mut found = children_of(list, "argument");
    let argument = found.next()?;
    let alone = found.next().is_none() && child(list, "','").is_none();
    (alone && argument.children.len() == 1).then(|| argument.children.first()).flatten()
}

/// The function of an argument, an arrow function or a function expression.
fn handler(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    child(argument, "anonymousFunction")
}

/// Whether the tokens read as one constant: `undefined`, `null`, `void 0`, a boolean, a number
/// or a string, an empty object or array, each with any parentheses around it.
fn is_constant(tokens: &[&str], kinds: &[&str]) -> bool {
    let mut start = 0;
    let mut end = tokens.len();
    while end - start >= 2 && tokens[start] == "(" && tokens[end - 1] == ")" {
        start += 1;
        end -= 1;
    }
    let (tokens, kinds) = (&tokens[start..end], &kinds[start..end]);
    match tokens {
        [word] => matches!(*word, "undefined" | "null") || is_literal(kinds[0]),
        ["{", "}"] | ["[", "]"] | ["void", "0"] => true,
        ["-" | "+", _] => is_literal(kinds[1]),
        _ => false,
    }
}

fn is_literal(kind: &str) -> bool {
    kind.ends_with("Literal")
}

fn constant_node(node: &SyntaxNode) -> bool {
    let leaves = leaves(node);
    let tokens: Vec<&str> = leaves.iter().map(|leaf| leaf_text(leaf)).collect();
    let kinds: Vec<&str> = leaves.iter().map(|leaf| leaf.kind.as_str()).collect();
    !tokens.is_empty() && is_constant(&tokens, &kinds)
}

/// Whether the body of the function yields nothing but a constant.
fn yields_constant(function: &SyntaxNode) -> bool {
    let owner = child(function, "arrowFunctionDeclaration").unwrap_or(function);
    let body = child(owner, "arrowFunctionBody").unwrap_or(owner);
    if let Some(block) = child(body, "functionBody") {
        return block_yields_constant(block);
    }
    child(body, EXPRESSION).is_some_and(constant_node)
}

fn block_yields_constant(block: &SyntaxNode) -> bool {
    match statements(block).as_slice() {
        [] => true,
        [only] => only.kind == "returnStatement" && children_of(only, "expressionSequence").all(constant_node),
        _ => false,
    }
}

/// Whether the handler of the call never reads its error. A body that only yields a constant
/// holds no name, so it cannot read the error whatever the parameter is called.
fn swallows(call: &SyntaxNode) -> bool {
    let Some(function) = only_argument(call).and_then(handler) else { return false };
    !holds_comment(function) && yields_constant(function)
}

impl RuleCheck for SwallowedRejectionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| called_property(visit.node).map(|name| (visit.node, name)))
            .filter(|(call, _)| swallows(call))
            .map(|(_, name)| RuleMatch::at(name.span, self.message.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::checks::smells::tree::fixtures::parsed;

    fn found(path: &str, text: &str) -> Vec<(usize, usize)> {
        let (unit, tree) = parsed(path, text);
        let check = SwallowedRejectionCheck::new("m".to_owned());
        check.matches(&tree, &unit).iter().filter_map(|found| found.span).map(|span| (span.start_line(), span.start_column())).collect()
    }

    #[test]
    fn a_handler_that_yields_a_constant_is_reported_at_the_catch_name() {
        assert_eq!(found("a.ts", "p.catch(() => null);"), vec![(1, 3)]);
    }

    #[test]
    fn a_handler_that_reads_its_error_is_left_alone() {
        assert!(found("a.ts", "p.catch((e) => e);\np.catch((e) => { return e; });").is_empty());
    }

    #[test]
    fn a_handler_that_calls_something_or_names_a_function_is_left_alone() {
        assert!(found("a.ts", "p.catch(() => log());\np.catch(log);\np.catch(console.error);").is_empty());
    }

    #[test]
    fn a_comment_in_the_handler_explains_the_choice() {
        assert!(found("a.ts", "p.catch(() => {\n  // optional\n});").is_empty());
    }

    #[test]
    fn a_handler_with_two_statements_is_left_alone() {
        assert!(found("a.ts", "p.catch(() => { a = 1; return null; });").is_empty());
    }

    #[test]
    fn a_method_named_catch_that_is_not_called_is_left_alone() {
        assert!(found("a.ts", "class Q { catch(h: () => void) {} }\nconst c = q.catch;").is_empty());
    }

    #[test]
    fn a_call_with_two_arguments_is_left_alone() {
        assert!(found("a.ts", "p.catch(() => null, 1);").is_empty());
    }

    #[test]
    fn the_javascript_tree_is_read_the_same_way() {
        assert_eq!(found("a.js", "p.catch(function (_) { return; });\np.catch(e => e);"), vec![(1, 3)]);
    }

    #[test]
    fn constants_are_told_from_expressions() {
        let words = |text: &str| -> Vec<String> { text.split(' ').map(str::to_owned).collect() };
        for constant in ["void 0", "- 1", "( { } )", "[ ]", "null"] {
            let tokens = words(constant);
            let tokens: Vec<&str> = tokens.iter().map(String::as_str).collect();
            let kinds: Vec<&str> = tokens.iter().map(|token| if token.chars().all(|c| c.is_ascii_digit()) { "DecimalLiteral" } else { "'x'" }).collect();
            assert!(is_constant(&tokens, &kinds), "{constant}");
        }
        assert!(!is_constant(&["a"], &["Identifier"]));
        assert!(!is_constant(&["{", "a", "}"], &["'{'", "Identifier", "'}'"]));
    }
}
