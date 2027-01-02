//! The size and complexity checks: conditions, class lines, nesting depth and function counts.
use super::{child, fill};
use crate::domain::checks::kotlin::source_tokens::{descendants, text_of};
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{
    COMMENT_KIND, RuleCheck, first_descendant, leaves, text, visits,
};
use ward_analysis_engine::domain::rule::RuleMatch;

const NAME: &str = "simpleIdentifier";
const FUNCTION: &str = "functionDeclaration";

/// Reports the condition of an `if`, `while` or `do-while` that chains too many logical
/// operators, as detekt's `complex-condition` does: the count is the number of `&&` and `||`
/// operators plus one, and the rule reports when it reaches the threshold.
pub struct KotlinComplexConditionCheck {
    /// The statement kinds whose condition is checked.
    pub kinds: BTreeSet<String>,
    /// The count at which a condition is reported.
    pub threshold: usize,
    /// The message; `{value}` is the count and `{max}` the threshold.
    pub message: String,
}

/// Counts the operators of the condition, leaving out the bodies of lambdas and anonymous
/// functions.
fn count_operators(node: &SyntaxNode) -> usize {
    if node.kind == "functionLiteral" || node.kind == "objectLiteral" {
        return 0;
    }
    let own = usize::from(node.kind == "'&&'" || node.kind == "'||'");
    own + node.children.iter().map(count_operators).sum::<usize>()
}

impl RuleCheck for KotlinComplexConditionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter_map(|visit| child(visit.node, "expression"))
            .filter_map(|condition| {
                let operators = count_operators(condition);
                let count = operators + 1;
                (operators > 0 && count >= self.threshold).then(|| {
                    let message = fill(
                        &self.message,
                        &count.to_string(),
                        &self.threshold.to_string(),
                    );
                    RuleMatch::at(condition.span, message)
                })
            })
            .collect()
    }
}

/// Reports a Kotlin class or object whose lines of code exceed the limit, as detekt's
/// `large-class` does: blank and comment lines do not count, and the lines of a nested or inner
/// class belong to that class, so a large nested class does not make its outer class large.
pub struct KotlinClassLinesCheck {
    /// The kinds measured.
    pub kinds: BTreeSet<String>,
    /// The most lines allowed.
    pub max: usize,
    /// The message; `{value}` is the count and `{max}` the limit.
    pub message: String,
}

fn line_count(node: &SyntaxNode) -> usize {
    let mut lines = HashSet::new();
    collect_lines(node, true, &mut lines);
    lines.len()
}

fn collect_lines(node: &SyntaxNode, root: bool, lines: &mut HashSet<usize>) {
    const NESTED: [&str; 4] = [
        "classDeclaration",
        "objectDeclaration",
        "companionObject",
        "objectLiteral",
    ];
    if !root && NESTED.contains(&node.kind.as_str()) {
        return;
    }
    if node.children.is_empty() {
        if node.kind != COMMENT_KIND && !text_of(node).trim().is_empty() {
            lines.insert(node.span.start_line());
        }
        return;
    }
    node.children
        .iter()
        .for_each(|c| collect_lines(c, false, lines));
}

impl RuleCheck for KotlinClassLinesCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        visits(root, &|kind| self.kinds.contains(kind))
            .into_iter()
            .filter_map(|visit| {
                let count = line_count(visit.node);
                (count > self.max).then(|| {
                    let message = fill(&self.message, &count.to_string(), &self.max.to_string());
                    RuleMatch::at(visit.node.span, message)
                })
            })
            .collect()
    }
}

const IF: &str = "ifExpression";
const NESTING: [&str; 5] = [
    "whenExpression",
    "tryExpression",
    "forExpression",
    "whileExpression",
    "doWhileExpression",
];
const BODY_OWNERS: [&str; 4] = [IF, "forExpression", "whileExpression", "doWhileExpression"];
const NESTING_CALLS: [&str; 6] = ["run", "let", "apply", "with", "use", "forEach"];
const NAME_SKIP: [&str; 7] = [
    "modifierList",
    "functionModifierList",
    "annotation",
    "typeParameters",
    "receiverType",
    "type",
    "contextParameters",
];

/// Reports a function whose blocks nest deeper than `max`, as detekt's `NestedBlockDepth` does.
/// An `if`, `when`, loop, `try` and the lambda of `run`, `let`, `apply`, `with`, `use` or
/// `forEach` each add one level. An `else if` adds none, and neither does an `if` that is the
/// unbraced body of another `if` or a loop. A call to any other function is not entered.
/// Functions declared inside the function add to its depth and are also reported on their own.
pub struct KotlinNestingDepthCheck {
    /// The deepest level allowed.
    pub max: usize,
    /// The message; `{value}` is the depth and `{max}` the limit.
    pub message: String,
}

impl RuleCheck for KotlinNestingDepthCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let skip: BTreeSet<String> = NAME_SKIP.iter().map(|k| (*k).to_owned()).collect();
        visits(root, &|kind| kind == FUNCTION)
            .into_iter()
            .filter_map(|visit| {
                let name = first_descendant(visit.node, NAME, &skip)?;
                let depth = deepest(visit.node, 0, false);
                (depth > self.max).then(|| {
                    let message = fill(&self.message, &depth.to_string(), &self.max.to_string());
                    RuleMatch::at(name.span, message)
                })
            })
            .collect()
    }
}

/// The deepest level reached below `node`; `unbraced` tells that the node is the whole unbraced
/// body of an `if` or a loop.
fn deepest(node: &SyntaxNode, depth: usize, unbraced: bool) -> usize {
    if node.kind == "postfixUnaryExpression" {
        return unary(node, depth, unbraced);
    }
    let opens = NESTING.contains(&node.kind.as_str()) || (node.kind == IF && !unbraced);
    let own = depth + usize::from(opens);
    node.children
        .iter()
        .map(|c| deepest(c, own, is_unbraced_body(node, c, unbraced)))
        .fold(own, usize::max)
}

fn is_unbraced_body(parent: &SyntaxNode, child: &SyntaxNode, unbraced: bool) -> bool {
    if child.kind == "controlStructureBody" {
        return BODY_OWNERS.contains(&parent.kind.as_str());
    }
    unbraced && parent.children.len() == 1
}

/// A chain of calls and member accesses: a call to a function that does not nest is skipped.
fn unary(node: &SyntaxNode, depth: usize, unbraced: bool) -> usize {
    let parts = &node.children;
    let call = is_call(parts);
    parts
        .iter()
        .enumerate()
        .map(|(index, part)| {
            if call && index == 1 {
                nesting_call(node, part, depth)
            } else {
                deepest(part, depth, unbraced && parts.len() == 1)
            }
        })
        .fold(depth, usize::max)
}

fn is_call(parts: &[SyntaxNode]) -> bool {
    parts.len() > 1
        && callee_name(&parts[0]).is_some()
        && parts[1].kind == "postfixUnaryOperation"
        && parts[1].children.iter().any(|p| p.kind == "callSuffix")
}

fn nesting_call(node: &SyntaxNode, operation: &SyntaxNode, depth: usize) -> usize {
    let name = callee_name(&node.children[0]).unwrap_or_default();
    if !NESTING_CALLS.contains(&name.as_str()) {
        return depth;
    }
    let lambda = descendants(operation)
        .iter()
        .any(|p| p.kind == "annotatedLambda");
    let inside = depth + usize::from(lambda);
    inside.max(deepest(operation, inside, false))
}

fn callee_name(head: &SyntaxNode) -> Option<String> {
    let mut current = head;
    while current.kind != NAME && current.children.len() == 1 {
        current = &current.children[0];
    }
    (current.kind == NAME).then(|| text(current))
}

/// The threshold of each container and the functions that do not count.
#[derive(Debug, Clone, Copy)]
pub struct FunctionCountPolicy {
    /// The threshold of a file.
    pub files: usize,
    /// The threshold of a class.
    pub classes: usize,
    /// The threshold of an interface.
    pub interfaces: usize,
    /// The threshold of an object.
    pub objects: usize,
    /// The threshold of an enum.
    pub enums: usize,
    /// Whether private functions are skipped.
    pub ignore_private: bool,
    /// Whether overriding functions are skipped.
    pub ignore_overridden: bool,
    /// Whether deprecated functions are skipped.
    pub ignore_deprecated: bool,
}

/// Reports a file, class, interface, object or enum that declares too many functions, as
/// detekt's `too-many-functions` does. A file counts its top-level functions; a class counts the
/// functions in its own body, not those of nested classes. Each container has its own threshold,
/// and a container is reported when its count reaches it.
pub struct KotlinFunctionCountCheck {
    /// The thresholds and the functions that do not count.
    pub policy: FunctionCountPolicy,
    /// The message; `{value}` is the count and `{max}` the threshold.
    pub message: String,
}

impl RuleCheck for KotlinFunctionCountCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let containers = ["kotlinFile", "classDeclaration", "objectDeclaration"];
        visits(root, &|kind| containers.contains(&kind))
            .into_iter()
            .filter_map(|visit| {
                let node = visit.node;
                let (functions, threshold) = match node.kind.as_str() {
                    "kotlinFile" => (top_level(node), self.policy.files),
                    "objectDeclaration" => (members(node), self.policy.objects),
                    _ => (members(node), self.class_threshold(node)),
                };
                self.report(node, &functions, threshold)
            })
            .collect()
    }
}

impl KotlinFunctionCountCheck {
    fn report(
        &self,
        node: &SyntaxNode,
        functions: &[&SyntaxNode],
        threshold: usize,
    ) -> Option<RuleMatch> {
        let count = functions.iter().filter(|f| self.counts(f)).count();
        (count >= threshold).then(|| {
            let message = fill(&self.message, &count.to_string(), &threshold.to_string());
            RuleMatch::at(node.span, message)
        })
    }

    fn class_threshold(&self, clazz: &SyntaxNode) -> usize {
        if clazz.children.iter().any(|c| c.kind == "'interface'") {
            self.policy.interfaces
        } else if is_enum(clazz) {
            self.policy.enums
        } else {
            self.policy.classes
        }
    }

    fn counts(&self, function: &SyntaxNode) -> bool {
        let policy = &self.policy;
        !(policy.ignore_private && has_modifier(function, "private"))
            && !(policy.ignore_overridden && has_modifier(function, "override"))
            && !(policy.ignore_deprecated && has_modifier(function, "Deprecated"))
    }
}

fn top_level(file: &SyntaxNode) -> Vec<&SyntaxNode> {
    file.children
        .iter()
        .filter(|c| c.kind == "topLevelObject")
        .flat_map(|top| &top.children)
        .filter(|c| c.kind == FUNCTION)
        .collect()
}

fn members(owner: &SyntaxNode) -> Vec<&SyntaxNode> {
    owner
        .children
        .iter()
        .find(|c| c.kind == "classBody" || c.kind == "enumClassBody")
        .map(|body| {
            body.children
                .iter()
                .filter(|c| c.kind == "classMemberDeclaration")
                .flat_map(|member| &member.children)
                .filter(|c| c.kind == FUNCTION)
                .collect()
        })
        .unwrap_or_default()
}

fn is_enum(clazz: &SyntaxNode) -> bool {
    clazz
        .children
        .iter()
        .filter(|c| c.kind.starts_with("modifier"))
        .any(|c| has_leaf(c, "enum"))
}

fn has_modifier(function: &SyntaxNode, word: &str) -> bool {
    function
        .children
        .iter()
        .filter(|c| c.kind.starts_with("modifier") || c.kind.ends_with("ModifierList"))
        .any(|c| has_leaf(c, word))
}

fn has_leaf(node: &SyntaxNode, word: &str) -> bool {
    leaves(node).iter().any(|leaf| text_of(leaf) == word)
}
