//! A value that the code shows cannot be negative: a length or a size, `Math.abs`, a counting
//! loop variable, or a local or parameter that nothing changes and a condition bounds below.
use super::call_exempt::called_name;
use super::support::all_descendants;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

const EXPRESSION: &str = "expression";

/// Whether the left side of `(x % 2) == 1` at `visit` is shown not to be negative.
#[must_use]
pub fn non_negative_operand(visit: &Visit<'_>) -> bool {
    let Some(value) = visit.node.children.first().map(strip).and_then(|rem| rem.children.first()).map(strip) else {
        return false;
    };
    if measures(value) {
        return true;
    }
    single_name(value).is_some_and(|name| bounded_name(&name, visit))
}

fn strip(expression: &SyntaxNode) -> &SyntaxNode {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [_, inner, _] => strip(inner),
            _ => expression,
        },
        _ => expression,
    }
}

fn single_name(expression: &SyntaxNode) -> Option<String> {
    match expression.children.as_slice() {
        [primary] if primary.kind == "primary" => match primary.children.as_slice() {
            [only] if only.kind == "identifier" => Some(text(only)),
            _ => None,
        },
        _ => None,
    }
}

/// `s.length()`, `list.size()`, `array.length` or `Math.abs(x)`.
fn measures(expression: &SyntaxNode) -> bool {
    let written = text(expression);
    let call = called_name(expression);
    let no_argument = written.ends_with("()");
    let measured = matches!(call.as_deref(), Some("length" | "size")) && no_argument;
    let absolute = call.as_deref() == Some("abs") && written.starts_with("Math.");
    let array = matches!(expression.children.as_slice(), [_, dot, name] if dot.kind == "'.'" && name.kind == "identifier" && text(name) == "length");
    measured || absolute || array
}

fn bounded_name(name: &str, visit: &Visit<'_>) -> bool {
    let Some(method) = visit
        .ancestors
        .iter()
        .rev()
        .find(|a| matches!(a.kind.as_str(), "methodDeclaration" | "constructorDeclaration" | "lambdaExpression"))
    else {
        return false;
    };
    let changes = changes_of(method, name);
    if counting_loop(name, visit, &changes) {
        return true;
    }
    changes.is_empty() && (measured_local(method, name) || guarded(name, visit))
}

/// The places in `scope` that change the variable `name`.
fn changes_of<'a>(scope: &'a SyntaxNode, name: &str) -> Vec<&'a SyntaxNode> {
    all_descendants(scope)
        .into_iter()
        .filter(|node| node.kind == EXPRESSION)
        .filter(|node| {
            let parts = &node.children;
            let written = |at: usize| parts.get(at).is_some_and(|p| text(p) == name);
            let step = |at: usize| parts.get(at).is_some_and(|p| matches!(p.kind.as_str(), "'++'" | "'--'"));
            let assigns = parts.get(1).is_some_and(|op| {
                matches!(op.kind.as_str(), "'='" | "'+='" | "'-='" | "'*='" | "'/='" | "'%='" | "'&='" | "'|='" | "'^='" | "'<<='" | "'>>='" | "'>>>='")
            });
            (assigns && written(0)) || (step(1) && written(0)) || (step(0) && written(1))
        })
        .collect()
}

/// `int name = s.length();`
fn measured_local(method: &SyntaxNode, name: &str) -> bool {
    all_descendants(method).into_iter().any(|node| {
        node.kind == "variableDeclarator"
            && node.children.first().is_some_and(|id| text(id) == name)
            && node
                .children
                .last()
                .and_then(|init| init.children.first())
                .is_some_and(|value| measures(value))
    })
}

/// The variable of `for (int name = 0; ...; name++)` that nothing else changes.
fn counting_loop(name: &str, visit: &Visit<'_>, changes: &[&SyntaxNode]) -> bool {
    let header = visit.ancestors.iter().rev().filter(|a| a.kind == "statement").find_map(|statement| {
        statement.children.iter().find(|c| c.kind == "forControl")
    });
    let Some(control) = header else {
        return false;
    };
    let from_zero = all_descendants(control).into_iter().any(|node| {
        node.kind == "variableDeclarator"
            && node.children.first().is_some_and(|id| text(id) == name)
            && node.children.last().is_some_and(|init| text(init).chars().all(|c| c.is_ascii_digit()))
    });
    let upward = format!("{name}++");
    let forward = format!("++{name}");
    from_zero && changes.iter().all(|change| {
        let written = text(change);
        written == upward || written == forward || written.strip_prefix(&format!("{name}+=")).is_some_and(|by| by.chars().all(|c| c.is_ascii_digit()))
    })
}

/// Whether a condition that must have held to reach `visit` bounds `name` below by zero.
fn guarded(name: &str, visit: &Visit<'_>) -> bool {
    let chain: Vec<&SyntaxNode> = visit.ancestors.iter().copied().chain([visit.node]).collect();
    chain.windows(2).any(|pair| {
        let (parent, child) = (pair[0], pair[1]);
        by_operator(parent, child, name) || by_if(parent, child, name) || after_exit(parent, child, name)
    })
}

/// `n >= 0 && child`, `n < 0 || child` and the branches of a ternary.
fn by_operator(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    match parent.children.as_slice() {
        [left, op, right] if right.span == child.span && op.kind == "'&&'" => proves(left, name),
        [left, op, right] if right.span == child.span && op.kind == "'||'" => refutes(left, name),
        [condition, question, then, _, other] if question.kind == "'?'" => {
            (then.span == child.span && proves(condition, name)) || (other.span == child.span && refutes(condition, name))
        }
        _ => false,
    }
}

/// The branches of an `if`.
fn by_if(parent: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    let parts = &parent.children;
    if parent.kind != "statement" || parts.first().is_none_or(|k| k.kind != "'if'") {
        return false;
    }
    let Some(condition) = parts.get(2) else {
        return false;
    };
    let then = parts.get(4).is_some_and(|s| s.span == child.span);
    let other = parts.get(6).is_some_and(|s| s.span == child.span);
    (then && proves(condition, name)) || (other && refutes(condition, name))
}

/// An earlier `if (n < 0) return;` of the same block.
fn after_exit(block: &SyntaxNode, child: &SyntaxNode, name: &str) -> bool {
    if block.kind != "block" || child.kind != "blockStatement" {
        return false;
    }
    block
        .children
        .iter()
        .take_while(|statement| statement.span != child.span)
        .filter_map(|statement| statement.children.first())
        .any(|statement| {
            let parts = &statement.children;
            parts.len() == 5 && parts[0].kind == "'if'" && refutes(&parts[2], name) && leaves(&parts[4])
        })
}

/// Whether the statement always jumps away.
fn leaves(statement: &SyntaxNode) -> bool {
    match statement.children.first() {
        Some(first) if first.kind == "block" => match first.children.as_slice() {
            [_, only, _] => only.children.first().is_some_and(leaves),
            _ => false,
        },
        Some(first) => matches!(first.kind.as_str(), "'return'" | "'throw'" | "'continue'" | "'break'"),
        None => false,
    }
}

/// Whether the condition being true means `name` is at least zero.
fn proves(condition: &SyntaxNode, name: &str) -> bool {
    let condition = strip(condition);
    match condition.children.as_slice() {
        [left, op, right] if op.kind == "'&&'" => proves(left, name) || proves(right, name),
        _ => {
            let written = text(condition);
            [format!("{name}>=0"), format!("{name}>0"), format!("0<={name}"), format!("0<{name}")].contains(&written)
        }
    }
}

/// Whether the condition being false means `name` is at least zero.
fn refutes(condition: &SyntaxNode, name: &str) -> bool {
    let condition = strip(condition);
    match condition.children.as_slice() {
        [left, op, right] if op.kind == "'||'" => refutes(left, name) || refutes(right, name),
        _ => {
            let written = text(condition);
            [format!("{name}<0"), format!("{name}<=0"), format!("0>{name}"), format!("0>={name}")].contains(&written)
        }
    }
}
