//! A remainder that the code around it makes non-negative: `Math.abs(h % n)`, `(h % n + n) % n`
//! and a local that is shifted by `n` when it is below zero.
use crate::domain::checks::calls::call_exempt::{call_taking, called_name};
use crate::domain::checks::handed_over::unwrapped;
use crate::domain::checks::shadowing::redefines;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{Visit, text};

/// Whether the sign of the remainder at `visit` (`value % divisor`) is corrected.
#[must_use]
pub fn corrected(visit: &Visit<'_>) -> bool {
    let Some(divisor) = visit.node.children.last().map(text) else {
        return false;
    };
    let value = unwrapped(Visit {
        node: visit.node,
        ancestors: visit.ancestors.clone(),
    });
    made_absolute(&value) || shifted(&value, &divisor) || shifted_local(&value, &divisor)
}

fn made_absolute(value: &Visit<'_>) -> bool {
    call_taking(value).is_some_and(|call| {
        let on_math = call.children.first().is_some_and(|receiver| {
            let written = text(receiver);
            written == "Math" || written == "java.lang.Math" || written == "StrictMath"
        });
        let own = value.ancestors.first().is_some_and(|root| redefines(root, "Math", &["java.lang"]));
        on_math && !own && called_name(call).as_deref() == Some("abs")
    })
}

/// `(h % n + n) % n`.
fn shifted(value: &Visit<'_>, divisor: &str) -> bool {
    let mut up = value.ancestors.iter().rev();
    let (Some(sum), Some(parens), Some(inner), Some(outer)) = (up.next(), up.next(), up.next(), up.next()) else {
        return false;
    };
    binary(sum, "'+'").is_some_and(|(_, added)| text(added) == divisor)
        && parens.kind == "primary"
        && inner.kind == "expression"
        && binary(outer, "'%'").is_some_and(|(left, right)| left.span == inner.span && text(right) == divisor)
}

fn binary<'a>(expression: &'a SyntaxNode, operator: &str) -> Option<(&'a SyntaxNode, &'a SyntaxNode)> {
    match expression.children.as_slice() {
        [left, sign, right] if sign.kind == operator => Some((left, right)),
        _ => None,
    }
}

/// `int r = h % n;` followed by `if (r < 0) r += n;` or `return r < 0 ? r + n : r;`.
fn shifted_local(value: &Visit<'_>, divisor: &str) -> bool {
    let mut up = value.ancestors.iter().rev();
    if up.next().is_none_or(|node| node.kind != "variableInitializer") {
        return false;
    }
    let Some(name) = up.next().and_then(|d| d.children.iter().find(|c| c.kind == "variableDeclaratorId")).map(text) else {
        return false;
    };
    let Some(at) = value.ancestors.iter().rposition(|node| node.kind == "blockStatement") else {
        return false;
    };
    let Some(block) = value.ancestors[..at].last() else {
        return false;
    };
    let next = block
        .children
        .iter()
        .skip_while(|statement| statement.span != value.ancestors[at].span)
        .nth(1)
        .map(text);
    next.is_some_and(|written| {
        let add = [format!("{name}+={divisor};"), format!("{name}={name}+{divisor};")];
        add.iter().any(|body| written == format!("if({name}<0){body}") || written == format!("if({name}<0){{{body}}}"))
            || written == format!("return{name}<0?{name}+{divisor}:{name};")
    })
}
