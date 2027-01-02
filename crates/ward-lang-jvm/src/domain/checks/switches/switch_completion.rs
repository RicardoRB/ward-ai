//! Whether the compiler needs the `default` of a switch statement for a `return`.
//!
//! An old-style enum switch statement need not be exhaustive (JLS 14.11.2), so without `default` it
//! can complete normally (JLS 14.22). Where it cannot with `default`, and nothing follows it up to
//! the end of a method or lambda that returns a value, or of the block of a switch expression rule,
//! the code then stops compiling. Where this cannot be decided the statement is taken to complete
//! normally, which keeps the finding.
use crate::domain::checks::jnodes::kids;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::text;

const BLOCK: &str = "block";
const BLOCK_STATEMENT: &str = "blockStatement";
const STATEMENT: &str = "statement";
const GROUP: &str = "switchBlockStatementGroup";
const LABEL: &str = "switchLabel";
/// A `break` below one of these leaves it, not the statement around it.
const BREAK_TARGETS: [&str; 5] = ["'switch'", "'for'", "'while'", "'do'", "switchExpression"];
const ABRUPT: [&str; 5] = ["'return'", "'throw'", "'yield'", "'continue'", "'break'"];
const DEFERRED: [&str; 2] = ["lambdaExpression", "classBody"];

/// Whether removing `default` lets the end of a body that must return a value be reached. `chain`
/// runs from the root to the switch statement.
pub fn needed(chain: &[&SyntaxNode]) -> bool {
    let Some(switch) = chain.last() else {
        return false;
    };
    !switch_completes(switch, None) && end_needs_value(chain)
}

fn first_kind(statement: &SyntaxNode) -> &str {
    statement.children.first().map_or("", |c| c.kind.as_str())
}

/// Whether the statement can complete normally.
fn completes(statement: &SyntaxNode) -> bool {
    let first = first_kind(statement);
    match first {
        BLOCK => block_completes(&statement.children[0]),
        "'synchronized'" => statement.child(BLOCK).is_none_or(block_completes),
        "'if'" => {
            let branches = kids(statement, STATEMENT);
            branches.len() < 2 || branches.into_iter().any(completes)
        }
        "'try'" => try_completes(statement),
        "'switch'" => switch_completes(statement, None),
        _ => !ABRUPT.contains(&first),
    }
}

/// Whether every statement directly in the block or switch group can complete normally.
fn block_completes(holder: &SyntaxNode) -> bool {
    kids(holder, BLOCK_STATEMENT).into_iter().filter_map(|s| s.child(STATEMENT)).all(completes)
}

fn catches_complete(statement: &SyntaxNode, except: Option<&SyntaxNode>) -> bool {
    kids(statement, "catchClause")
        .into_iter()
        .filter(|clause| except.is_none_or(|e| !std::ptr::eq(*clause, e)))
        .any(|clause| clause.child(BLOCK).is_none_or(block_completes))
}

fn try_completes(statement: &SyntaxNode) -> bool {
    let finally = statement.child("finallyBlock").and_then(|f| f.child(BLOCK)).is_none_or(block_completes);
    finally && (statement.child(BLOCK).is_none_or(block_completes) || catches_complete(statement, None))
}

/// Whether a switch statement with a `default` can complete normally. `label` is the label of the
/// statement that holds it.
fn switch_completes(switch: &SyntaxNode, label: Option<&str>) -> bool {
    let labels = kids(switch, GROUP).into_iter().flat_map(|g| kids(g, LABEL)).chain(kids(switch, LABEL));
    let has_default = labels.into_iter().any(|l| l.child("'default'").is_some());
    let trailing = switch.child(LABEL).is_some();
    !has_default
        || trailing
        || breaks(switch, label, false)
        || kids(switch, GROUP).last().is_none_or(|group| block_completes(group))
}

/// Whether a `break` below `node` leaves the statement the search started at. `nested` says that an
/// unlabelled one is taken by a statement in between.
fn breaks(node: &SyntaxNode, label: Option<&str>, nested: bool) -> bool {
    node.children.iter().filter(|c| !DEFERRED.contains(&c.kind.as_str())).any(|child| {
        if child.kind == STATEMENT && first_kind(child) == "'break'" {
            return match child.child("identifier") {
                Some(target) => label == Some(text(target).as_str()),
                None => !nested,
            };
        }
        let takes = child.kind == STATEMENT && BREAK_TARGETS.contains(&first_kind(child)) || child.kind == "switchExpression";
        breaks(child, label, nested || takes)
    })
}

fn is_last(holder: &SyntaxNode, kind: &str, child: &SyntaxNode) -> bool {
    kids(holder, kind).last().is_some_and(|last| std::ptr::eq::<SyntaxNode>(*last, child))
}

/// Whether completing normally after the last statement of `chain`, which does not so far, breaks
/// a rule of the compiler further up.
fn end_needs_value(chain: &[&SyntaxNode]) -> bool {
    let [above @ .., parent, statement] = chain else {
        return false;
    };
    match parent.kind.as_str() {
        BLOCK_STATEMENT => above.last().is_some_and(|holder| is_last(holder, BLOCK_STATEMENT, parent) && holder_needs_value(above)),
        STATEMENT => compound_needs_value(&chain[..chain.len() - 1], statement),
        _ => false,
    }
}

/// The same for `statement`, a direct part of the compound statement that ends `chain`.
fn compound_needs_value(chain: &[&SyntaxNode], statement: &SyntaxNode) -> bool {
    let Some(parent) = chain.last() else {
        return false;
    };
    let completes_otherwise = match first_kind(parent) {
        "'if'" => {
            let branches = kids(parent, STATEMENT);
            branches.len() < 2 || branches.into_iter().any(|b| !std::ptr::eq(b, statement) && completes(b))
        }
        "identifier" => parent.child("identifier").is_none_or(|l| breaks(statement, Some(&text(l)), true)),
        _ => true,
    };
    !completes_otherwise && end_needs_value(chain)
}

/// The same for the last statement of the block or switch group that ends `chain`.
fn holder_needs_value(chain: &[&SyntaxNode]) -> bool {
    let [above @ .., parent, holder] = chain else {
        return false;
    };
    match holder.kind.as_str() {
        // the last group of an outer switch that so far cannot complete either; an earlier one
        // falls through
        GROUP => is_last(parent, GROUP, holder) && !switch_completes(parent, None) && end_needs_value(chain.split_last().map_or(chain, |(_, rest)| rest)),
        // colon rules of a switch expression fall through, so only the last one ends it
        "switchRuleOutcome" => matches!(above, [rest @ .., switch] if in_value_switch(above) && !rest.is_empty() && is_last(switch, "switchLabeledRule", parent)),
        BLOCK => block_needs_value(above, parent, holder),
        _ => false,
    }
}

/// The same for the end of `block`, a part of `parent`.
fn block_needs_value(above: &[&SyntaxNode], parent: &SyntaxNode, block: &SyntaxNode) -> bool {
    let mut through = above.to_vec();
    through.push(parent);
    match parent.kind.as_str() {
        "methodBody" => above.last().is_some_and(|method| returns_value(method)),
        "lambdaBody" => value_returns(block),
        "switchRuleOutcome" => matches!(above, [rest @ .., _rule] if in_value_switch(rest)),
        "catchClause" => above.last().is_some_and(|statement| {
            !statement.child(BLOCK).is_none_or(block_completes) && !catches_complete(statement, Some(parent)) && end_needs_value(above)
        }),
        STATEMENT => match first_kind(parent) {
            BLOCK | "'synchronized'" => end_needs_value(&through),
            "'try'" => parent.child(BLOCK).is_some_and(|b| std::ptr::eq(b, block)) && !catches_complete(parent, None) && end_needs_value(&through),
            _ => false,
        },
        _ => false,
    }
}

fn returns_value(method: &SyntaxNode) -> bool {
    method.kind == "methodDeclaration" && method.child("typeTypeOrVoid").is_some_and(|t| t.child("'void'").is_none())
}

/// Whether a lambda body has a `return` with a value of its own.
fn value_returns(node: &SyntaxNode) -> bool {
    node.children.iter().filter(|c| !DEFERRED.contains(&c.kind.as_str())).any(|child| {
        child.kind == STATEMENT && first_kind(child) == "'return'" && child.child("expression").is_some() || value_returns(child)
    })
}

/// Whether the switch that ends `chain` is used for its value, not as a statement.
fn in_value_switch(chain: &[&SyntaxNode]) -> bool {
    matches!(chain, [.., holder, switch] if switch.kind == "switchExpression" && holder.kind != STATEMENT)
}
