//! The eslint checks of functions that never read `this`: class methods and bound functions.

use super::tree::{arguments_of, child_of, has_child, is_arrow, leaf_text};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const ANONYMOUS: &str = "anonymousFunction";

/// Whether `node` starts a function or class whose `this` is its own. An arrow function keeps the
/// `this` of the code around it.
fn owns_this(node: &SyntaxNode) -> bool {
    match node.kind.as_str() {
        "functionDeclaration" | "classDeclaration" | "classExpression" | "propertyMemberDeclaration"
        | "methodDefinition" | "constructorDeclaration" | "getAccessor" | "setAccessor"
        | "generatorMethod" => true,
        "propertyAssignment" => has_child(node, "functionBody"),
        ANONYMOUS => !is_arrow(node),
        _ => false,
    }
}

/// Whether `nodes` read `this` or `super`, without looking into functions that have their own.
fn reads_this(nodes: &[SyntaxNode]) -> bool {
    nodes.iter().any(|node| {
        node.kind == "'this'"
            || node.kind == "'super'"
            || (!owns_this(node) && reads_this(&node.children))
    })
}

/// Reports an instance method, getter or setter that never reads `this` or `super`, like ESLint
/// `class-methods-use-this`. A static method, a constructor, a method of an overriding class
/// member and a method without a body are not reported.
#[derive(Debug, Clone)]
pub struct ClassMethodsUseThisCheck {
    message: String,
}

impl ClassMethodsUseThisCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    /// The nodes whose `this` a class element's body reads, when the element is an instance
    /// method. The TypeScript tree puts the modifiers in a `propertyMemberBase`, the JavaScript
    /// tree puts `static` before the method as an identifier.
    fn body_of(element: &SyntaxNode) -> Option<&[SyntaxNode]> {
        let inner = child_of(element, "propertyMemberDeclaration").or_else(|| child_of(element, "methodDefinition"))?;
        let base = child_of(inner, "propertyMemberBase");
        let is_static = base.is_some_and(|base| has_child(base, "'static'"))
            || element.children.iter().any(|child| child.kind == "'static'" || (child.kind == "identifier" && leaf_text(child) == "static"));
        // `toJSON` is the hook `JSON.stringify` calls on the instance, so it must stay an instance method.
        let constructor = child_of(inner, "classElementName").or_else(|| child_of(inner, "propertyName")).is_some_and(|name| matches!(leaf_text(name).as_str(), "constructor" | "toJSON"));
        if is_static || constructor || is_decorated(element) || base.is_some_and(|base| has_child(base, "overrideModifier")) {
            return None;
        }
        let function = ["getAccessor", "setAccessor"]
            .iter()
            .find_map(|kind| child_of(inner, kind))
            .or_else(|| (has_child(inner, "callSignature") || inner.kind == "methodDefinition").then_some(inner))?;
        has_child(function, "functionBody").then_some(function.children.as_slice())
    }

    /// `inherits` tells that the class around the node extends or implements a type: its methods
    /// may carry out the contract of that type, which needs an instance method.
    fn collect(&self, node: &SyntaxNode, inherits: bool, matches: &mut Vec<RuleMatch>) {
        let inherits = if is_class(node) { has_heritage(node) } else { inherits };
        if node.kind == "classElement"
            && !inherits
            && Self::body_of(node).is_some_and(|body| !reads_this(body))
        {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        for child in &node.children {
            self.collect(child, inherits, matches);
        }
    }
}

/// Whether a decorator is on the element: a framework calls a decorated method on the instance
/// (a route handler, a lifecycle hook), so it cannot be static.
fn is_decorated(element: &SyntaxNode) -> bool {
    element.kind == "decoratorList" || element.kind == "decorator" || (element.kind != "functionBody" && element.children.iter().any(is_decorated))
}

/// A class declaration, or a class in an expression, which the tree gives as the `class` keyword
/// and its parts directly under the expression.
fn is_class(node: &SyntaxNode) -> bool {
    node.kind == "classDeclaration"
        || node.kind == "classExpression"
        || node.children.first().is_some_and(|first| first.kind == "'class'")
}

/// Whether the class names a base class or an implemented type before its elements.
fn has_heritage(class: &SyntaxNode) -> bool {
    fn names_type(node: &SyntaxNode) -> bool {
        node.kind == "classExtendsClause"
            || node.kind == "implementsClause"
            || node.kind == "'extends'"
            || (node.kind != "classElement" && node.children.iter().any(names_type))
    }
    class.children.iter().any(names_type)
}

impl RuleCheck for ClassMethodsUseThisCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, false, &mut matches);
        matches
    }
}

/// The function that `(function () {}).bind(value)` binds, when the call has exactly one argument.
fn bound_function(call: &SyntaxNode) -> Option<&SyntaxNode> {
    let [callee, arguments] = call.children.as_slice() else {
        return None;
    };
    if arguments.kind != "arguments" || callee.kind != "singleExpression" {
        return None;
    }
    let [target, dot, name] = callee.children.as_slice() else {
        return None;
    };
    if dot.kind != "'.'" || leaf_text(name) != "bind" {
        return None;
    }
    if arguments_of(arguments).len() != 1 {
        return None;
    }
    let mut function = target;
    while let [open, inner, close] = function.children.as_slice() {
        if open.kind != "'('" || close.kind != "')'" {
            break;
        }
        function = child_of(inner, "singleExpression").filter(|_| inner.children.len() == 1)?;
    }
    child_of_function(function)
}

fn child_of_function(expression: &SyntaxNode) -> Option<&SyntaxNode> {
    match expression.children.as_slice() {
        [only] if only.kind == ANONYMOUS => Some(only),
        _ => None,
    }
}

/// Reports `.bind(value)` on a function expression that never reads `this`, like ESLint
/// `no-extra-bind`; binding an arrow function is always useless.
#[derive(Debug, Clone)]
pub struct ExtraBindCheck {
    message: String,
}

impl ExtraBindCheck {
    /// The check.
    #[must_use]
    pub const fn new(message: String) -> Self {
        Self { message }
    }

    fn collect(&self, node: &SyntaxNode, matches: &mut Vec<RuleMatch>) {
        if node.kind == "singleExpression"
            && let Some(function) = bound_function(node)
            && (is_arrow(function) || !reads_this(&function.children))
        {
            matches.push(RuleMatch::at(node.span, self.message.clone()));
        }
        for child in &node.children {
            self.collect(child, matches);
        }
    }
}

impl RuleCheck for ExtraBindCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut matches = Vec::new();
        self.collect(root, &mut matches);
        matches
    }
}
