//! Java checks on `switch` groups and boolean expressions.
use super::jnodes::kids;
use super::support::{FindBoxed, Hit};
use ward_analysis_api::domain::ir::{Span, SyntaxNode};
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;

const STATEMENT: &str = "statement";
const BLOCK_STATEMENT: &str = "blockStatement";
const LABEL: &str = "switchLabel";
const GROUP: &str = "switchBlockStatementGroup";
const LEAVING: [&str; 5] = ["'break'", "'continue'", "'return'", "'throw'", "'yield'"];
const EXPRESSION: &str = "expression";

struct Group<'a> {
    labels: Vec<&'a SyntaxNode>,
    statements: Vec<&'a SyntaxNode>,
}

fn groups(switch: &SyntaxNode) -> Vec<Group<'_>> {
    switch
        .children
        .iter()
        .filter_map(|child| match child.kind.as_str() {
            GROUP => Some(Group { labels: kids(child, LABEL), statements: kids(child, BLOCK_STATEMENT) }),
            LABEL => Some(Group { labels: vec![child], statements: Vec::new() }),
            _ => None,
        })
        .collect()
}

fn first_leaf(node: &SyntaxNode) -> &SyntaxNode {
    node.children.first().map_or(node, first_leaf)
}

fn leaves(statement: &SyntaxNode) -> bool {
    if LEAVING.contains(&first_leaf(statement).kind.as_str()) {
        return true;
    }
    let inner: Vec<&SyntaxNode> = kids(statement, STATEMENT)
        .into_iter()
        .flat_map(|child| kids(child, "block"))
        .flat_map(|block| kids(block, BLOCK_STATEMENT))
        .collect();
    inner.last().is_some_and(|last| leaves(last))
}

fn marked(source: &str, statement: &Span, label: &Span, mark: &JavaRegex) -> bool {
    let (from, to) = (statement.end_offset(), label.start_offset());
    from <= to && to <= source.chars().count() && {
        let between: String = source.chars().skip(from).take(to - from).collect();
        mark.is_match(&between)
    }
}

/// A case group that runs into the next one.
pub fn fall_through(check_last: bool) -> FindBoxed {
    let mark = JavaRegex::new("(?i)falls?[ -]?thr(?:u|ough)")
        .unwrap_or_else(|error| panic!("invalid built-in pattern: {error}"));
    Box::new(move |root, unit| {
        let mut hits = Vec::new();
        for visit in visits(root, &|k| k == STATEMENT) {
            if !visit.node.children.iter().any(|c| c.kind == "'switch'") {
                continue;
            }
            let all = groups(visit.node);
            for (index, group) in all.iter().enumerate() {
                let last = index + 1 == all.len();
                let Some(final_statement) = group.statements.last() else { continue };
                if last && !check_last {
                    continue;
                }
                let target = &all[if last { index } else { index + 1 }];
                let Some(label) = target.labels.first() else { continue };
                let meant = !last && marked(unit.text(), &final_statement.span, &label.span, &mark);
                if !leaves(final_statement) && !meant {
                    hits.push(Hit::at(label.span));
                }
            }
        }
        hits
    })
}

fn is_literal(operand: &SyntaxNode) -> bool {
    operand.kind == EXPRESSION && matches!(text(operand).as_str(), "true" | "false")
}

fn redundant(parts: &[SyntaxNode]) -> bool {
    let binary = parts.len() == 3
        && matches!(parts[1].kind.as_str(), "'=='" | "'!='" | "'&&'" | "'||'")
        && (is_literal(&parts[0]) || is_literal(&parts[2]));
    let negation = parts.len() == 2 && parts[0].kind == "'!'" && is_literal(&parts[1]);
    let ternary = parts.len() == 5
        && parts[1].kind == "'?'"
        && is_literal(&parts[2])
        && is_literal(&parts[4]);
    binary || negation || ternary
}

/// A boolean expression with a boolean literal operand.
pub fn simplify_boolean() -> FindBoxed {
    Box::new(|root, _| {
        visits(root, &|k| k == EXPRESSION)
            .into_iter()
            .map(|v| v.node)
            .filter(|node| redundant(&node.children))
            .map(|node| Hit::at(node.span))
            .collect()
    })
}
