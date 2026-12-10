//! The check of a `shell` option handed to a call that starts a process.

use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{RuleCheck, Visit, text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

static SHELL: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new("^shell:(?:true|[\"'`][^\"'`]+[\"'`])$").expect("the shell pattern")
});
static MODULE: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new("[\"'](?:node:)?child_process[\"']|[\"']execa[\"']").expect("the module pattern")
});
static PROCESS_CALL: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new(concat!(
        "^(?:[\\w$]+\\.)*(?:spawn|spawnSync|exec|execSync|execFile|execFileSync|fork|execa|",
        "execaSync|execaNode|execaCommand|execaCommandSync)\\("
    ))
    .expect("the process call pattern")
});
static NAME: LazyLock<JavaRegex> =
    LazyLock::new(|| JavaRegex::new("^[\\w$]+").expect("the name pattern"));

const ARGUMENTS: &str = "arguments";
const WRAPPERS: [&str; 4] = [
    "objectLiteral",
    "singleExpression",
    "argument",
    "argumentList",
];

/// Reports a `shell` property whose value is `true` or a path, when its object is an argument of a
/// call that starts a process (the `child_process` functions and `execa`), directly or through a
/// variable that is handed to such a call. A file that imports neither module is left alone.
#[derive(Debug, Clone)]
pub struct ShellOptionCheck {
    message: String,
}

fn is_process_call(node: &SyntaxNode) -> bool {
    PROCESS_CALL.is_match(&text(node))
}

fn has_argument(call: &SyntaxNode, name: &str) -> bool {
    call.children
        .iter()
        .filter(|child| child.kind == ARGUMENTS)
        .flat_map(|arguments| arguments.children.iter())
        .flat_map(|child| {
            if child.kind == "argumentList" {
                child.children.iter().collect::<Vec<_>>()
            } else {
                vec![child]
            }
        })
        .any(|argument| text(argument) == name)
}

fn handed_to_process(root: &SyntaxNode, declaration: &SyntaxNode) -> bool {
    let Some(name) = NAME.captures(&text(declaration)) else {
        return false;
    };
    let name = name.text(0);
    visits(root, &|kind| kind == "singleExpression")
        .into_iter()
        .any(|visit| is_process_call(visit.node) && has_argument(visit.node, name))
}

fn is_process_option(root: &SyntaxNode, visit: &Visit<'_>) -> bool {
    let up: Vec<&SyntaxNode> = visit.ancestors.iter().rev().copied().collect();
    let Some(stop) = up
        .iter()
        .position(|node| !WRAPPERS.contains(&node.kind.as_str()))
    else {
        return false;
    };
    let owner = up[stop];
    if owner.kind == ARGUMENTS {
        return up.get(stop + 1).is_some_and(|call| is_process_call(call));
    }
    owner.kind == "variableDeclaration" && handed_to_process(root, owner)
}

impl ShellOptionCheck {
    /// The check with the message of each finding.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }
}

impl RuleCheck for ShellOptionCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        if !MODULE.is_match(&text(root)) {
            return Vec::new();
        }
        visits(root, &|kind| kind == "propertyAssignment")
            .into_iter()
            .filter(|visit| {
                SHELL.is_whole_match(&text(visit.node)) && is_process_option(root, visit)
            })
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}
