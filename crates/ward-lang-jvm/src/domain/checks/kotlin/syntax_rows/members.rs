//! The finders that read the members of one class: `equals` and `hashCode`, `clone`, the
//! visibility of members and the state of exceptions.
use super::{Options, child, function_name, has_modifier, has_token, member_functions, parameter_types};
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::SyntaxNode;
use ward_analysis_engine::domain::check::{text, visits};
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

const ANY_OR_NULL: &str = "Any?";
const NOT_EXTENDED: [&str; 4] = ["open", "abstract", "sealed", "enum"];

static THROWABLE_SUPER: LazyLock<JavaRegex> = LazyLock::new(|| {
    JavaRegex::new("(?:\\w+\\.)*(?:\\w*Exception|\\w*Error|Throwable)(?:<.*>)?(?:\\(.*\\))?")
        .expect("a valid built-in pattern")
});

fn class_bodies(root: &SyntaxNode) -> Vec<&SyntaxNode> {
    visits(root, &|kind| kind == "classBody")
        .into_iter()
        .map(|visit| visit.node)
        .collect()
}

fn is_equals(function: &SyntaxNode) -> bool {
    function_name(function) == "equals" && parameter_types(function).len() == 1
}

fn takes_any(function: &SyntaxNode) -> bool {
    parameter_types(function) == [ANY_OR_NULL]
}

/// Each `equals` of a class body that takes something other than `Any?`, when the body has no
/// `equals(Any?)`: a covariant `equals` that does not override the real one.
#[must_use]
pub fn covariant_equals(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for body in class_bodies(root) {
        let equals: Vec<_> = member_functions(body).into_iter().filter(|f| is_equals(f)).collect();
        if equals.iter().any(|f| takes_any(f)) {
            continue;
        }
        found.extend(equals.iter().map(|f| RuleMatch::at(f.span, options.say(""))));
    }
    found
}

/// A class body that declares `equals(Any?)` without `hashCode()`, or `hashCode()` without
/// `equals(Any?)`.
#[must_use]
pub fn equals_hash_code(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for body in class_bodies(root) {
        let functions = member_functions(body);
        let equals = functions.iter().find(|f| is_equals(f) && takes_any(f));
        let hash = functions
            .iter()
            .find(|f| function_name(f) == "hashCode" && parameter_types(f).is_empty());
        match (equals, hash) {
            (Some(function), None) => found.push(RuleMatch::at(function.span, options.say("equals"))),
            (None, Some(function)) => found.push(RuleMatch::at(function.span, options.say("hashCode"))),
            _ => {}
        }
    }
    found
}

/// Each `clone()` declared as a member of a class.
#[must_use]
pub fn no_clone(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    class_bodies(root)
        .into_iter()
        .flat_map(member_functions)
        .filter(|f| function_name(f) == "clone" && parameter_types(f).is_empty())
        .map(|f| RuleMatch::at(f.span, options.say("clone")))
        .collect()
}

/// A class that cannot be extended and declares a `protected` member that overrides nothing.
#[must_use]
pub fn protected_member_in_final_class(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "classDeclaration") {
        let class = visit.node;
        if !has_token(class, "class") || NOT_EXTENDED.iter().any(|word| has_modifier(class, word)) {
            continue;
        }
        let Some(body) = child(class, "classBody") else { continue };
        for member in body.children.iter().filter(|m| m.kind == "classMemberDeclaration") {
            let Some(declaration) = member.children.iter().find(|c| is_function_or_property(c)) else {
                continue;
            };
            if has_modifier(declaration, "protected") && !has_modifier(declaration, "override") {
                found.push(RuleMatch::at(declaration.span, options.say("")));
            }
        }
    }
    found
}

fn is_function_or_property(node: &SyntaxNode) -> bool {
    node.kind == "functionDeclaration" || node.kind == "propertyDeclaration"
}

/// A `var` in the constructor or the body of a class that extends an exception or an error.
#[must_use]
pub fn mutable_exception(root: &SyntaxNode, options: &Options) -> Vec<RuleMatch> {
    let mut found = Vec::new();
    for visit in visits(root, &|kind| kind == "classDeclaration") {
        let class = visit.node;
        if !extends_throwable(class) {
            continue;
        }
        found.extend(mutable_state(class).into_iter().map(|node| RuleMatch::at(node.span, options.say(""))));
    }
    found
}

fn extends_throwable(class: &SyntaxNode) -> bool {
    child(class, "delegationSpecifiers").is_some_and(|supers| {
        supers
            .children
            .iter()
            .filter(|c| c.kind == "delegationSpecifier")
            .any(|c| THROWABLE_SUPER.is_whole_match(&text(c)))
    })
}

fn mutable_state(class: &SyntaxNode) -> Vec<&SyntaxNode> {
    let parameters = child(class, "primaryConstructor")
        .and_then(|constructor| child(constructor, "classParameters"))
        .into_iter()
        .flat_map(|list| list.children.iter())
        .filter(|c| c.kind == "classParameter" && has_token(c, "var"));
    let properties = child(class, "classBody")
        .into_iter()
        .flat_map(|body| body.children.iter())
        .filter(|m| m.kind == "classMemberDeclaration")
        .filter_map(|m| child(m, "propertyDeclaration"))
        .filter(|p| has_token(p, "var"));
    parameters.chain(properties).collect()
}
