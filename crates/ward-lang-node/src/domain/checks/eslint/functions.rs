//! The eslint checks of function bodies: `arguments`, setter returns and inner declarations.

use super::tree::{NESTED_BODIES, SINGLE, has_child, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const PREFER_REST_FUNCTIONS: [&str; 7] = [
    "functionDeclaration",
    "methodDefinition",
    "constructorDeclaration",
    "propertyMemberDeclaration",
    "getAccessor",
    "setAccessor",
    "propertyAssignment",
];
const ARROW: &str = "arrowFunctionDeclaration";
const ANONYMOUS: &str = "anonymousFunction";

/// Reports each use of `arguments` in a non-arrow function, like ESLint `prefer-rest-params`. A
/// non-computed member access such as `arguments.length` is allowed; a computed access
/// `arguments[0]` and any other use, such as a call argument, is reported.
#[derive(Debug, Clone)]
pub struct PreferRestParamsCheck {
    message: String,
}

impl PreferRestParamsCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect<'t>(
        &self,
        node: &'t SyntaxNode,
        ancestors: &mut Vec<&'t SyntaxNode>,
        matches: &mut Vec<RuleMatch>,
    ) {
        if node.kind == "identifier"
            && leaf_text(node) == "arguments"
            && !Self::is_a_name(ancestors)
            && Self::reportable(ancestors)
        {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        ancestors.push(node);
        for child in &node.children {
            self.collect(child, ancestors, matches);
        }
        ancestors.pop();
    }

    /// The identifier is a property name (`{ arguments: 1 }`) or the name after a dot
    /// (`spy.arguments`), not a use of the arguments object.
    fn is_a_name(ancestors: &[&SyntaxNode]) -> bool {
        let [.., owner, parent] = ancestors else {
            return false;
        };
        parent.kind == "identifierName"
            && (owner.kind == "propertyName"
                || owner.children.windows(2).any(|pair| {
                    pair[0].kind == "'.'" && std::ptr::eq(&pair[1], *parent)
                }))
    }

    /// The nearest non-arrow function owns this use, and the use is not a non-computed member
    /// access on `arguments`.
    fn reportable(ancestors: &[&SyntaxNode]) -> bool {
        let up: Vec<&SyntaxNode> = ancestors.iter().rev().copied().collect();
        Self::owner_is_function(&up) && !Self::is_non_computed_member(&up)
    }

    fn owner_is_function(up: &[&SyntaxNode]) -> bool {
        up.iter().any(|ancestor| {
            PREFER_REST_FUNCTIONS.contains(&ancestor.kind.as_str())
                || (ancestor.kind == ANONYMOUS && !has_child(ancestor, ARROW))
        })
    }

    /// The use is the object of a member access written with a dot: the identifier sits in an
    /// expression, which sits in the member expression.
    fn is_non_computed_member(up: &[&SyntaxNode]) -> bool {
        let Some(expression) = up.iter().position(|node| node.kind == SINGLE) else {
            return false;
        };
        let Some(member) = up.get(expression + 1) else {
            return false;
        };
        let object = up[expression];
        member.kind == SINGLE
            && has_child(member, "'.'")
            && member
                .children
                .first()
                .is_some_and(|first| std::ptr::eq(first, object))
    }
}

impl RuleCheck for PreferRestParamsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut Vec::new(), &mut matches);
        matches
    }
}

const RETURN: &str = "returnStatement";

/// The return statements of a body, without those of nested functions and classes.
pub(super) fn returns_in<'t>(nodes: &'t [SyntaxNode], returns: &mut Vec<&'t SyntaxNode>) {
    for node in nodes {
        if node.kind == RETURN {
            returns.push(node);
        }
        if !NESTED_BODIES.contains(&node.kind.as_str()) {
            returns_in(&node.children, returns);
        }
    }
}

/// Reports a `return` with a value in a setter, like ESLint `no-setter-return`. A nested function,
/// arrow function or class inside the setter has its own returns, so they are not reported.
#[derive(Debug, Clone)]
pub struct SetterReturnCheck {
    message: String,
}

impl SetterReturnCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "setAccessor" || has_child(node, "setter") {
            let mut returns = Vec::new();
            returns_in(&node.children, &mut returns);
            matches.extend(
                returns
                    .into_iter()
                    .filter(|statement| has_child(statement, "expressionSequence"))
                    .map(|statement| RuleMatch::at(statement.span, self.message.clone())),
            );
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for SetterReturnCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}

const FUNCTION: &str = "functionDeclaration";
const VARIABLE_LIST: &str = "variableDeclarationList";
const VARIABLE_STATEMENT: &str = "variableStatement";
const ROOT_OWNERS: [&str; 2] = ["program", "functionBody"];
const ROOT_WRAPPERS: [&str; 5] = [
    "sourceElement",
    "statement",
    "exportStatement",
    "declaration",
    VARIABLE_STATEMENT,
];

/// Reports a function declaration, or with `both` a `var` declaration, outside the root of a
/// program or function body, like ESLint `no-inner-declarations`. In strict code a block-scoped
/// function declaration is allowed unless block-scoped functions are disallowed.
#[derive(Debug, Clone)]
pub struct InnerDeclarationsCheck {
    both: bool,
    allow_block_scoped_functions: bool,
    message: String,
}

impl InnerDeclarationsCheck {
    /// The check: whether `var` declarations are checked too, and whether a function declaration
    /// in a block is allowed.
    #[must_use]
    pub const fn new(both: bool, allow_block_scoped_functions: bool, message: String) -> Self {
        Self {
            both,
            allow_block_scoped_functions,
            message,
        }
    }

    /// Walks the tree; `root` tells whether a node is at the root of its statement list.
    fn walk(&self, node: &SyntaxNode, parent: &str, root: bool, matches: &mut Vec<RuleMatch>) {
        if node.kind == "sourceElements" {
            let child_root = ROOT_OWNERS.contains(&parent);
            for child in &node.children {
                self.walk(child, &node.kind, child_root, matches);
            }
            return;
        }
        if self.reported(node, parent, root) {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        let child_root = root && ROOT_WRAPPERS.contains(&node.kind.as_str());
        for child in &node.children {
            self.walk(child, &node.kind, child_root, matches);
        }
    }

    /// A declaration outside the root. A `var` statement holds its modifier directly in one
    /// grammar and in its list in another, so a list inside a statement is not checked again.
    fn reported(&self, node: &SyntaxNode, parent: &str, root: bool) -> bool {
        if root {
            return false;
        }
        if node.kind == FUNCTION {
            return !self.allow_block_scoped_functions;
        }
        if !self.both {
            return false;
        }
        if node.kind == VARIABLE_STATEMENT {
            return Self::is_var(node);
        }
        node.kind == VARIABLE_LIST && parent != VARIABLE_STATEMENT && Self::is_var(node)
    }

    /// Whether a statement or list is a `var` one: its modifier is its own or its list's.
    fn is_var(node: &SyntaxNode) -> bool {
        Self::has_var_modifier(node)
            || node
                .children
                .iter()
                .any(|child| child.kind == VARIABLE_LIST && Self::has_var_modifier(child))
    }

    fn has_var_modifier(node: &SyntaxNode) -> bool {
        node.children
            .iter()
            .any(|child| child.kind == "varModifier" && leaf_text(child) == "var")
    }
}

impl RuleCheck for InnerDeclarationsCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.walk(root, "", false, &mut matches);
        matches
    }
}
