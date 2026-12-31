//! `swift-block-based-kvo`: key value observing with `forKeyPath`. A key that is a parameter or a loop
//! variable is a string known at run time, for which there is no key path.
use super::trees::{child, compact, descendants, leaves, token};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const LABEL: &str = "forKeyPath";
/// The nodes whose declarations end with them.
const BLOCKS: [&str; 4] = ["statements", "code_block", "closure_expression", "switch_case"];

/// The check of the rule.
pub struct BlockBasedKvo {
    /// The rule's message.
    pub message: String,
}

impl RuleCheck for BlockBasedKvo {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        walk(root, &mut Vec::new(), &mut found);
        found.into_iter().map(|node| RuleMatch::at(node.span, self.message.clone())).collect()
    }
}

/// `run_time` holds the parameters and loop variables that are in scope at `node`.
fn walk<'a>(node: &'a SyntaxNode, run_time: &mut Vec<String>, found: &mut Vec<&'a SyntaxNode>) {
    let outer = run_time.len();
    run_time.extend(bound_names(node));
    // the names a block declares again are gone only inside it
    let before = (BLOCKS.contains(&node.kind.as_str()) && !run_time.is_empty()).then(|| run_time.clone());
    if adds_observer(node, run_time) || observes(node) {
        found.push(node);
    }
    for part in &node.children {
        walk(part, run_time, found);
        if !run_time.is_empty()
            && let Some(name) = constant_name(part)
        {
            run_time.retain(|bound| *bound != name);
        }
    }
    run_time.truncate(outer);
    if let Some(before) = before {
        *run_time = before;
    }
}

/// The name a statement declares again with a literal, such as `let key = "name"`.
fn constant_name(statement: &SyntaxNode) -> Option<String> {
    if !matches!(statement.kind.as_str(), "statement" | "statement__next") {
        return None;
    }
    // only the declaration itself, not one somewhere inside the statement
    let declaration = child(statement, "declaration")?.children.first()?;
    if !matches!(declaration.kind.as_str(), "constant_declaration" | "variable_declaration") {
        return None;
    }
    let declared = descendants(declaration, "pattern_initializer").into_iter().next()?;
    let value = child(declared, "initializer").map(compact)?;
    (value.starts_with("=\"") && !value.contains("\\("))
        .then(|| child(declared, "pattern").map(compact))
        .flatten()
}

/// The names that `node` binds to a value of its caller or of a sequence.
fn bound_names(node: &SyntaxNode) -> Vec<String> {
    let binders: Vec<&SyntaxNode> = match node.kind.as_str() {
        "for_in_statement" => child(node, "pattern").into_iter().collect(),
        "closure_expression" => child(node, "closure_signature").into_iter().collect(),
        "function_declaration" | "initializer_declaration" => node
            .children
            .iter()
            .filter(|part| !part.kind.ends_with("_body") && part.kind != "code_block")
            .flat_map(|part| descendants(part, "local_parameter_name"))
            .collect(),
        _ => Vec::new(),
    };
    binders.into_iter().flat_map(leaves).filter_map(token).map(str::to_owned).collect()
}

/// `object.addObserver(…, forKeyPath: key, …)` with a key that is no run-time string.
fn adds_observer(node: &SyntaxNode, run_time: &[String]) -> bool {
    let [callee, clause] = node.children.as_slice() else { return false };
    node.kind == "postfix_expression"
        && clause.kind == "function_call_argument_clause"
        && compact(callee).ends_with(".addObserver")
        && arguments(clause).into_iter().any(|argument| match argument.children.as_slice() {
            [label, _, value] => compact(label) == LABEL && !run_time.contains(&compact(value)),
            _ => false,
        })
}

fn arguments(clause: &SyntaxNode) -> Vec<&SyntaxNode> {
    child(clause, "function_call_argument_list")
        .unwrap_or(clause)
        .children
        .iter()
        .filter(|part| part.kind == "function_call_argument")
        .collect()
}

/// The `observeValue(forKeyPath:…)` that such an observation needs.
fn observes(node: &SyntaxNode) -> bool {
    node.kind == "function_declaration"
        && child(node, "function_name").is_some_and(|name| compact(name) == "observeValue")
        && child(node, "function_signature").is_some_and(|signature| {
            descendants(signature, "parameter").iter().any(|parameter| leaves(parameter).into_iter().filter_map(token).any(|text| text == LABEL))
        })
}
