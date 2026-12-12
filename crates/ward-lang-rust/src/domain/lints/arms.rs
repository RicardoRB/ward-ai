//! The arms of one `match` that spell the same body.
use super::Found;
use crate::domain::trees::text;
use ward_analysis_api::domain::ir::{Span, SyntaxNode};

/// One arm: its pattern, whether a guard follows it, its body and where it starts.
struct Arm {
    pattern: String,
    guarded: bool,
    body: String,
    span: Span,
}

/// Every arm without a guard whose body is the body of an earlier arm without a guard; the arm that would stay is not reported.
pub(super) fn match_same_arms(root: &SyntaxNode) -> Vec<Found> {
    let mut found = Vec::new();
    visit(root, &mut found);
    found
}

fn visit(node: &SyntaxNode, found: &mut Vec<Found>) {
    if node.kind == "matchArms" {
        scan(&arms(node), found);
    }
    node.children.iter().for_each(|child| visit(child, found));
}

fn arms(node: &SyntaxNode) -> Vec<Arm> {
    let mut arms = Vec::new();
    for (index, arm) in node.children.iter().enumerate().filter(|(_, c)| c.kind == "matchArm") {
        let arrow = node.children.get(index + 1).is_some_and(|c| c.kind == "'=>'");
        let Some(body) = node.children.get(index + 2).filter(|_| arrow) else { continue };
        arms.push(Arm {
            pattern: arm.children.first().map(text).unwrap_or_default(),
            guarded: arm.children.iter().any(|c| c.kind == "matchArmGuard"),
            body: text(body).trim_end_matches(',').to_owned(),
            span: arm.span,
        });
    }
    arms
}

fn scan(arms: &[Arm], found: &mut Vec<Found>) {
    for (index, arm) in arms.iter().enumerate() {
        let Some(earlier) = arms[..index].iter().find(|e| same(e, arm)) else { continue };
        let binds = binds(&arm.pattern) || binds(&earlier.pattern);
        found.push(if binds { Found::unsure(arm.span) } else { Found::sure(arm.span) });
    }
}

fn same(earlier: &Arm, arm: &Arm) -> bool {
    !earlier.guarded && !arm.guarded && earlier.pattern != "_" && arm.pattern != "_" && earlier.body == arm.body
}

/// Whether the pattern may bind a name, which could have another type in each arm.
fn binds(pattern: &str) -> bool {
    pattern.split(|c: char| !c.is_alphanumeric() && c != '_').any(|word| word.starts_with(|c: char| c.is_lowercase() || c == '_') && word != "_")
}
