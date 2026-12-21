//! The check of a `.catch(handler)` whose handler drops the rejection and returns a constant.

use super::tree::{child, children_of, holds_comment, statements, words};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Visit, leaf_text, leaves, visits};
use ward_analysis_engine::domain::rule::RuleMatch;

const EXPRESSION: &str = "singleExpression";

/// Reports `<expr>.catch(handler)` when the handler is a function that never reads its error and
/// only yields a constant, so a failed promise turns into a value that looks like success. A
/// handler that holds a comment is left alone: the comment explains the choice. A receiver that is
/// a local name or a `this` member is also left alone when the function (the class, for a member)
/// returns it, awaits it or passes it to a call, because the rejection is still observed.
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
    (found.next().is_none() && argument.children.len() == 1).then(|| argument.children.first()).flatten()
}

/// The function of an argument, an arrow function or a function expression.
fn handler(argument: &SyntaxNode) -> Option<&SyntaxNode> {
    child(argument, "anonymousFunction")
}

/// Whether the tokens read as one of the constants a failed promise must not turn into:
/// `undefined`, `null`, `false`, `void 0`, an empty object or an empty array, each with any
/// parentheses around it. A string, a number or `true` is a fallback value, not a dropped error.
fn is_constant(tokens: &[&str]) -> bool {
    let mut start = 0;
    let mut end = tokens.len();
    while end - start >= 2 && tokens[start] == "(" && tokens[end - 1] == ")" {
        start += 1;
        end -= 1;
    }
    matches!(&tokens[start..end], ["undefined" | "null" | "false"] | ["{", "}"] | ["[", "]"] | ["void", "0"])
}

fn constant_node(node: &SyntaxNode) -> bool {
    let leaves = leaves(node);
    let tokens: Vec<&str> = leaves.iter().map(|leaf| leaf_text(leaf)).collect();
    !tokens.is_empty() && is_constant(&tokens)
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

/// The words of the receiver of the `.catch` call when it is a local name or a `this` member.
fn tracked_receiver(call: &SyntaxNode) -> Option<Vec<&str>> {
    let callee = call.children.first()?;
    let receiver = callee.children.first().filter(|node| node.kind == EXPRESSION)?;
    let tokens = words(receiver);
    let name = |word: &&str| word.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$') && *word != "this";
    match tokens.as_slice() {
        [only] if name(only) => Some(tokens),
        ["this", ".", member] if name(member) => Some(tokens),
        _ => None,
    }
}

/// The part of the tree in which the receiver may be observed: the class for a `this` member (a
/// method can await what another method caught), else the function body, else the whole file.
fn observation_scope<'a>(visit: &Visit<'a>, receiver: &[&str], root: &'a SyntaxNode) -> &'a SyntaxNode {
    let wanted = if receiver.first() == Some(&"this") { "classTail" } else { "functionBody" };
    visit.ancestors.iter().rev().find(|node| node.kind == wanted).copied().unwrap_or(root)
}

/// Whether the expression sits where the caller sees a rejection: awaited, passed as an argument
/// or the body of an arrow function. A `return` is read in `observes`.
fn is_observed_position(parent: &SyntaxNode) -> bool {
    match parent.kind.as_str() {
        "argument" | "arrowFunctionBody" => true,
        EXPRESSION => parent.children.first().is_some_and(|first| first.kind == "'await'"),
        _ => false,
    }
}

/// Whether an expression with the words of `receiver` is returned, awaited or passed to a call
/// below `scope`, leaving out the `.catch` call `skip`.
fn observed_within(scope: &SyntaxNode, receiver: &[&str], skip: Option<&SyntaxNode>) -> bool {
    visits(scope, &|kind| kind == EXPRESSION).into_iter().any(|other| {
        let outside = !skip.is_some_and(|call| other.ancestors.iter().any(|node| std::ptr::eq(*node, call)));
        outside && words(other.node) == receiver && other.parent().is_some_and(|parent| observes(&other, parent))
    })
}

/// The local name on the right of `this.member = name`, when the node is that assignment.
fn aliased_local<'a>(node: &'a SyntaxNode, member: &[&str]) -> Option<Vec<&'a str>> {
    let [target, equals, source] = node.children.as_slice() else { return None };
    if equals.kind != "'='" || words(target) != member {
        return None;
    }
    let name = words(source);
    (name.len() == 1 && name[0] != "this" && name[0].chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$')).then_some(name)
}

/// Whether the class assigns the member from a local name that its function observes: one alias
/// step, no chains.
fn alias_observed(class: &SyntaxNode, member: &[&str]) -> bool {
    visits(class, &|kind| kind == EXPRESSION).into_iter().any(|assign| {
        let Some(name) = aliased_local(assign.node, member) else { return false };
        let function = assign.ancestors.iter().rev().find(|node| node.kind == "functionBody");
        function.is_some_and(|body| observed_within(body, &name, None))
    })
}

/// Whether the receiver of the `.catch` call is returned, awaited or passed to a call elsewhere in
/// its scope, so the rejection still reaches a caller that can handle it. A `this` member is also
/// observed through a local it is assigned from.
fn is_observed(call: &Visit<'_>, root: &SyntaxNode) -> bool {
    let Some(receiver) = tracked_receiver(call.node) else { return false };
    let scope = observation_scope(call, &receiver, root);
    observed_within(scope, &receiver, Some(call.node)) || (receiver.first() == Some(&"this") && alias_observed(scope, &receiver))
}

/// Whether the expression of `visit` is in a position of `parent` that observes it.
fn observes(visit: &Visit<'_>, parent: &SyntaxNode) -> bool {
    if parent.kind == "expressionSequence" {
        let grand = visit.ancestors.iter().rev().nth(1);
        return grand.is_some_and(|node| node.kind == "returnStatement");
    }
    is_observed_position(parent)
}

/// Whether the call is the object of a further member access that is not `then`, `catch` or
/// `finally`: a library whose `catch` is a fallback API, such as `schema.catch(() => null).parse(x)`.
fn is_chained(call: &Visit<'_>) -> bool {
    let Some(parent) = call.parent().filter(|parent| parent.kind == EXPRESSION) else { return false };
    let dotted = parent.children.iter().any(|node| matches!(node.kind.as_str(), "'.'" | "'?.'"));
    let first = parent.children.first().is_some_and(|first| std::ptr::eq(first, call.node));
    let property = child(parent, "identifierName").map(words);
    dotted && first && !property.is_some_and(|word| matches!(word.as_slice(), ["then"] | ["catch"] | ["finally"]))
}

impl RuleCheck for SwallowedRejectionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| kind == EXPRESSION)
            .into_iter()
            .filter_map(|visit| called_property(visit.node).map(|name| (visit, name)))
            .filter(|(visit, _)| swallows(visit.node) && !is_chained(visit) && !is_observed(visit, root))
            .map(|(_, name)| RuleMatch::at(name.span, self.message.clone()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::is_constant;

    #[test]
    fn only_the_listed_constants_count() {
        for constant in [vec!["void", "0"], vec!["(", "{", "}", ")"], vec!["[", "]"], vec!["null"], vec!["false"], vec!["undefined"]] {
            assert!(is_constant(&constant), "{constant:?}");
        }
        for fragment in [vec!["(", "null", "x"], vec!["x", "null", ")"]] {
            assert!(!is_constant(&fragment), "{fragment:?}");
        }
        for fallback in [vec!["true"], vec!["0"], vec!["\"x\""], vec!["-", "1"], vec!["a"], vec!["{", "a", "}"]] {
            assert!(!is_constant(&fallback), "{fallback:?}");
        }
    }
}
