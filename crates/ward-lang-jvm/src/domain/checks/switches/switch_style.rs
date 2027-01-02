//! Java checks on the shape of `switch` statements and expressions: the old colon form that an
//! arrow form replaces, pattern labels without a `null` label, and guards written as a nested `if`.
use crate::domain::checks::bindings::{Binding, is_loop, local_reassigned, plain_name, resolve};
use crate::domain::checks::jnodes::{kid, kids};
use crate::domain::checks::jsyntax::is_assignment;
use crate::domain::checks::style_nodes::{has_token, token};
use crate::domain::checks::finder_checks::{FindBoxed, Hit, all_descendants};
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, visits};

const GROUP: &str = "switchBlockStatementGroup";
const RULE: &str = "switchLabeledRule";
const BLOCK_STATEMENT: &str = "blockStatement";
const JUMPS: [&str; 5] = ["'break'", "'return'", "'throw'", "'continue'", "'yield'"];
const NESTED_BREAK_TARGETS: [&str; 4] = ["'for'", "'while'", "'do'", "'switch'"];

/// The `switch` keyword of a statement that is a colon-form switch.
fn colon_switch(statement: &SyntaxNode) -> Option<&SyntaxNode> {
    let keyword = token(statement, "'switch'")?;
    statement.children.iter().any(|c| c.kind == GROUP).then_some(keyword)
}

fn statements_of(group: &SyntaxNode) -> Vec<&SyntaxNode> {
    kids(group, BLOCK_STATEMENT).into_iter().filter_map(|b| kid(b, "statement")).collect()
}

fn ends_with_jump(statements: &[&SyntaxNode]) -> bool {
    statements.last().is_some_and(|last| JUMPS.iter().any(|jump| has_token(last, jump)))
}

/// A `break` that leaves the switch from the middle of a group, which an arrow form cannot say.
fn breaks_early(statements: &[&SyntaxNode]) -> bool {
    let early = &statements[..statements.len().saturating_sub(1)];
    early.iter().copied().any(contains_switch_break)
}

fn contains_switch_break(statement: &SyntaxNode) -> bool {
    if NESTED_BREAK_TARGETS.iter().any(|target| has_token(statement, target)) {
        return false;
    }
    let own_break = has_token(statement, "'break'") && statement.children.len() == 2;
    own_break || statement.children.iter().any(contains_switch_break)
}

fn group_converts(group: &SyntaxNode, last: bool) -> bool {
    let statements = statements_of(group);
    if statements.is_empty() {
        return !last;
    }
    (last || ends_with_jump(&statements)) && !breaks_early(&statements)
}

/// A colon-form switch statement whose groups an arrow form can express.
pub fn use_enhanced_switch() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "statement")
            .into_iter()
            .filter_map(|v| colon_switch(v.node).map(|keyword| (v.node, keyword)))
            .filter(|(statement, _)| {
                let groups = kids(statement, GROUP);
                let count = groups.len();
                groups.iter().enumerate().all(|(at, group)| group_converts(group, at + 1 == count))
            })
            .map(|(_, keyword)| Hit::at(keyword.span))
            .collect()
    })
}

/// A switch expression written with colon labels.
pub fn traditional_switch_expression() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == "switchExpression")
            .into_iter()
            .map(|v| v.node)
            .filter(|node| node.children.iter().any(|c| c.kind == GROUP || (c.kind == RULE && has_token(c, "':'"))))
            .filter_map(|node| token(node, "'switch'"))
            .map(|keyword| Hit::at(keyword.span))
            .collect()
    })
}

/// The `if` statement that is all of a rule body, written without an `else`.
fn lone_if(outcome: &SyntaxNode) -> Option<&SyntaxNode> {
    let statements: Vec<&SyntaxNode> = match kid(outcome, "block") {
        Some(block) => kids(block, BLOCK_STATEMENT),
        None => kids(outcome, BLOCK_STATEMENT),
    };
    let [only] = statements.as_slice() else {
        return None;
    };
    let statement = kid(only, "statement")?;
    let keyword = token(statement, "'if'")?;
    (!has_token(statement, "'else'")).then_some(keyword)
}

/// Whether the condition of the lone `if` reads a local or parameter that is reassigned, which a
/// guard may not read.
fn guard_would_not_compile(rule: &Visit) -> bool {
    let Some(method) = rule.ancestors.iter().rev().find(|node| {
        matches!(node.kind.as_str(), "methodDeclaration" | "constructorDeclaration")
    }) else {
        return false;
    };
    let statement = all_descendants(rule.node)
        .into_iter()
        .find(|node| node.kind == "statement" && node.children.first().is_some_and(|c| c.kind == "'if'"));
    let condition = statement.and_then(|s| kid(s, "expression"));
    condition.is_some_and(|condition| {
        std::iter::once(condition)
            .chain(all_descendants(condition))
            .filter_map(plain_name)
            .any(|name| match resolve(rule, &name) {
                Some(Binding::Local { value: None, scope }) => !assigned_once(scope, &name),
                Some(Binding::Local { scope, .. }) => local_reassigned(scope, &name),
                Some(Binding::Parameter) => local_reassigned(method, &name),
                Some(Binding::Field) | None => false,
            })
    })
}

/// Whether the local declared without a value in `scope` gets one by a single plain assignment
/// that no loop inside the scope repeats, so it is effectively final.
fn assigned_once(scope: &SyntaxNode, name: &str) -> bool {
    let writes = writes_below(scope, name, false);
    matches!(writes.as_slice(), [false])
}

/// For each write of `name` below `node`, whether it is compound or stands in a loop.
fn writes_below(node: &SyntaxNode, name: &str, repeated: bool) -> Vec<bool> {
    let mut found = Vec::new();
    for child in node.children.iter().filter(|child| child.kind != "classBody") {
        let repeated = repeated || is_loop(child);
        if let Some(plain) = write_of(child, name) {
            found.push(repeated || !plain);
        }
        found.extend(writes_below(child, name, repeated));
    }
    found
}

/// Whether `node` writes `name`, and then whether by `=`.
fn write_of(node: &SyntaxNode, name: &str) -> Option<bool> {
    let writes = |target: &SyntaxNode| plain_name(target).as_deref() == Some(name);
    if is_assignment(node) {
        let [target, operator, _] = node.children.as_slice() else {
            return None;
        };
        return writes(target).then(|| operator.kind == "'='");
    }
    let [first, second] = node.children.as_slice() else {
        return None;
    };
    let step = |part: &SyntaxNode| matches!(part.kind.as_str(), "'++'" | "'--'");
    (step(first) && writes(second) || step(second) && writes(first)).then_some(false)
}

/// A pattern case whose whole body is an `if` that a `when` guard replaces.
pub fn when_should_be_used() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == RULE)
            .into_iter()
            .filter(|v| kid(v.node, "casePattern").is_some() && kid(v.node, "guard").is_none())
            .filter(|v| !guard_would_not_compile(v))
            .filter_map(|v| lone_if(kid(v.node, "switchRuleOutcome")?))
            .map(|keyword| Hit::at(keyword.span))
            .collect()
    })
}

/// The label nodes of a switch: the part of each case before its body.
fn labels(switch: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut found = Vec::new();
    for child in &switch.children {
        if child.kind == RULE {
            let before = child.children.iter().take_while(|c| c.kind != "switchRuleOutcome");
            found.extend(before);
        } else if child.kind == GROUP {
            found.extend(kids(child, "switchLabel"));
        }
    }
    found
}

fn is_pattern_label(label: &SyntaxNode) -> bool {
    let old_style_type = label.kind == "switchLabel" && kid(label, "typeType").is_some();
    label.kind == "casePattern" || old_style_type || all_descendants(label).iter().any(|n| n.kind == "casePattern")
}

fn is_null_label(label: &SyntaxNode) -> bool {
    all_descendants(label).into_iter().any(|n| n.kind == "'null'")
}

fn switch_keyword(node: &SyntaxNode) -> Option<&SyntaxNode> {
    token(node, "'switch'")
}

/// A switch with pattern labels that has no `case null`.
pub fn missing_null_case_in_switch() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| matches!(k, "switchExpression" | "statement"))
            .into_iter()
            .map(|v| v.node)
            .filter(|node| switch_keyword(node).is_some())
            .filter(|node| {
                let labels = labels(node);
                labels.iter().any(|l| is_pattern_label(l)) && !labels.iter().any(|l| is_null_label(l))
            })
            .filter_map(switch_keyword)
            .map(|keyword| Hit::at(keyword.span))
            .collect()
    })
}
