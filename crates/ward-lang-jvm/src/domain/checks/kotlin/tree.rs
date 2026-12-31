//! The Kotlin checks of the `tree` family: detekt style checks that need the place of a node in
//! the tree.
use std::sync::LazyLock;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{
    RuleCheck, Visit, leaf_text, leaves, spaced_text, text, visits,
};
use ward_analysis_engine::domain::regex::Builtin;
use ward_analysis_engine::domain::regex::JavaRegex;
use ward_analysis_engine::domain::rule::RuleMatch;

/// How many levels up the object that owns a member stands.
const OWNER_DEPTH: usize = 3;

const PROPERTY: &str = "propertyDeclaration";
const FUNCTION: &str = "functionDeclaration";
const CLASS: &str = "classDeclaration";
const CLASS_BODY: &str = "classBody";
const MEMBER: &str = "classMemberDeclaration";
const JUMP: &str = "jumpExpression";
const LOOPS: [&str; 3] = ["forExpression", "whileExpression", "doWhileExpression"];

static CONSTANT_PROPERTY: LazyLock<Builtin> = LazyLock::new(|| {
    pattern(
        "(?:(?:public|internal|protected|private))?val\\w+\
         (?::(?:String|Int|Long|Short|Byte|Double|Float|Boolean))?\
         =(?:\"[^\"$\\n]*\"|-?\\d\\w*(?:\\.\\d\\w*)?|true|false)",
    )
});
static BARE_APPLY: LazyLock<Builtin> =
    LazyLock::new(|| pattern("\\.apply\\{(?:this\\.)?\\w+(?:=[^={}]+)?\\}$"));

fn pattern(text: &str) -> Builtin {
    Builtin::new(text)
}

fn of_kind<'a>(root: &'a SyntaxNode, kinds: &[&str]) -> Vec<Visit<'a>> {
    visits(root, &|kind| kinds.contains(&kind))
}

/// The message with `{value}` and `{max}` filled in.
fn fill(message: &str, value: usize, max: usize) -> String {
    message
        .replace("{value}", &value.to_string())
        .replace("{max}", &max.to_string())
}

/// Reports a property with a literal value that could be a `const val`, as detekt's `MayBeConst`
/// does: a top-level property or a member of an `object` or companion object with a visibility
/// modifier only, a literal value and no getter or delegate.
pub struct MayBeConstCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for MayBeConstCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        of_kind(root, &[PROPERTY])
            .into_iter()
            .filter(|visit| declared_at_constant_level(&visit.ancestors))
            .filter(|visit| CONSTANT_PROPERTY.is_whole_match(&text(visit.node)))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

/// A top-level property, or a member of an object: its class member, its body and the object.
fn declared_at_constant_level(ancestors: &[&SyntaxNode]) -> bool {
    let kind = |back: usize| ancestors[ancestors.len() - back].kind.as_str();
    let size = ancestors.len();
    size >= 1 && kind(1) == "topLevelObject"
        || size >= OWNER_DEPTH
        && kind(1) == MEMBER
        && kind(2) == CLASS_BODY
        && matches!(kind(OWNER_DEPTH), "objectDeclaration" | "companionObject")
}

/// Reports an `apply` call that is a whole statement, with a body of one member access, as
/// detekt's `UnnecessaryApply` does. An `apply` whose result is used is left alone.
pub struct UnnecessaryApplyCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for UnnecessaryApplyCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, &["postfixUnaryExpression"]) {
            let text = text(visit.node);
            // A return or throw is parsed into the call it returns, so its text starts with it.
            let jump = text.starts_with("return") || text.starts_with("throw");
            if !jump && BARE_APPLY.is_match(&text) && whole_statement(&visit, &text) {
                found.push(RuleMatch::at(visit.node.span, self.message.clone()));
            }
        }
        found
    }
}

fn whole_statement(visit: &Visit, own: &str) -> bool {
    visit
        .ancestors
        .iter()
        .rev()
        .find(|ancestor| ancestor.kind == "statement")
        .is_some_and(|statement| text(statement) == own)
}

const BUILDERS: [&str; 14] = [
    "arrayOf",
    "emptyArray",
    "booleanArrayOf",
    "byteArrayOf",
    "charArrayOf",
    "doubleArrayOf",
    "floatArrayOf",
    "intArrayOf",
    "longArrayOf",
    "shortArrayOf",
    "ubyteArrayOf",
    "uintArrayOf",
    "ulongArrayOf",
    "ushortArrayOf",
];

/// Reports each argument written with the spread operator, as detekt's `SpreadOperator` does,
/// except one that passes on a `vararg` parameter of an enclosing function or the arguments of
/// `main`, and one that builds its array in place.
pub struct SpreadOperatorCheck {
    /// The message of each finding.
    pub message: String,
}

impl RuleCheck for SpreadOperatorCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        let taken = redeclared(root);
        for visit in of_kind(root, &["valueArgument"]) {
            let text = text(visit.node);
            if let Some(name) = text.strip_prefix('*')
                && !passes_own_vararg(name.trim(), &visit)
                && !builds_the_array(visit.node, &taken)
            {
                found.push(RuleMatch::at(visit.node.span, self.message.clone()));
            }
        }
        found
    }
}

/// The names that the file declares as functions or imports from outside Kotlin, which then do not
/// mean the builders of the standard library.
fn redeclared(root: &SyntaxNode) -> Vec<String> {
    let declared = of_kind(root, &[FUNCTION])
        .into_iter()
        .filter_map(|visit| visit.node.children.iter().find(|c| c.kind == "identifier").map(text));
    let imported = of_kind(root, &["importHeader"]).into_iter().filter_map(|visit| {
        let path = visit.node.children.iter().find(|c| c.kind == "identifier").map(text)?;
        let (package, name) = path.rsplit_once('.')?;
        (package != "kotlin").then(|| name.to_owned())
    });
    declared.chain(imported).collect()
}

/// Whether the spread operand is a call that builds the array there, such as `arrayOf(..)`: the
/// compiler passes that array on without a copy.
fn builds_the_array(argument: &SyntaxNode, taken: &[String]) -> bool {
    let mut node = match argument.children.last() {
        Some(expression) => expression,
        None => return false,
    };
    while node.kind != "postfixUnaryExpression" && node.children.len() == 1 {
        node = &node.children[0];
    }
    let [callee, call] = node.children.as_slice() else { return false };
    BUILDERS.contains(&text(callee).as_str()) && !taken.contains(&text(callee)) && call.children.iter().all(|c| c.kind == "callSuffix")
}

fn passes_own_vararg(name: &str, visit: &Visit) -> bool {
    let Ok(declared) = JavaRegex::new(&format!("(?<![\\w$])(?:vararg\\s+|fun\\s+main\\s*\\(\\s*)\\Q{name}\\E\\s*:")) else {
        return false;
    };
    visit
        .ancestors
        .iter()
        .filter(|ancestor| ancestor.kind == FUNCTION)
        .any(|function| declared.is_match(&spaced_text(function)))
}

/// Reports a plain class whose body holds only a companion object, as detekt's
/// `UtilityClassWithPublicConstructor` does.
pub struct UtilityClassCheck {
    /// The message of each finding.
    pub message: String,
}

const NOT_PLAIN: [&str; 9] = [
    "interface",
    "open",
    "abstract",
    "sealed",
    "annotation",
    "enum",
    "inner",
    "actual",
    "expect",
];

impl RuleCheck for UtilityClassCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        of_kind(root, &[CLASS])
            .into_iter()
            .filter(|visit| only_companion(visit.node))
            .map(|visit| RuleMatch::at(visit.node.span, self.message.clone()))
            .collect()
    }
}

fn only_companion(node: &SyntaxNode) -> bool {
    let not_plain_child = node.children.iter().any(|c| {
        matches!(
            c.kind.as_str(),
            "primaryConstructor" | "delegationSpecifiers"
        )
    });
    if not_plain_child || header_words(node).iter().any(|w| NOT_PLAIN.contains(w)) {
        return false;
    }
    let Some(body) = node.children.iter().find(|c| c.kind == CLASS_BODY) else {
        return false;
    };
    let members: Vec<&SyntaxNode> = body
        .children
        .iter()
        .filter(|c| !c.children.is_empty())
        .collect();
    !members.is_empty()
        && members.iter().all(|member| {
            member.kind == MEMBER && member.children.iter().any(|c| c.kind == "companionObject")
        })
}

fn header_words(node: &SyntaxNode) -> Vec<&str> {
    node.children
        .iter()
        .filter(|child| child.kind != CLASS_BODY)
        .flat_map(|child| leaves(child))
        .map(leaf_text)
        .collect()
}

/// Reports a loop with more `break` and `continue` jumps than the limit, as detekt's
/// `LoopWithTooManyJumpStatements` does. Nested loops count on their own.
pub struct LoopJumpCheck {
    /// The message; `{value}` and `{max}` are filled in.
    pub message: String,
    /// The most jumps a loop may have.
    pub max: usize,
}

impl RuleCheck for LoopJumpCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, &LOOPS) {
            let count = count_jumps(visit.node);
            if count > self.max {
                let message = fill(&self.message, count, self.max);
                found.push(RuleMatch::at(visit.node.span, message));
            }
        }
        found
    }
}

fn count_jumps(node: &SyntaxNode) -> usize {
    node.children
        .iter()
        .filter(|child| !LOOPS.contains(&child.kind.as_str()))
        .map(|child| {
            usize::from(child.kind == JUMP && break_or_continue(child)) + count_jumps(child)
        })
        .sum()
}

fn break_or_continue(jump: &SyntaxNode) -> bool {
    let text = text(jump);
    text.starts_with("break") || text.starts_with("continue")
}

/// Reports a function with more `return` statements than the limit, as detekt's `ReturnCount`
/// does. Nested functions, objects and classes count on their own, a labelled return inside a
/// lambda does not count, and an `equals` function is left alone.
pub struct ReturnCountCheck {
    /// The message; `{value}` and `{max}` are filled in.
    pub message: String,
    /// The most returns a function may have.
    pub max: usize,
}

const OWN_BODIES: [&str; 4] = [FUNCTION, "anonymousFunction", "objectLiteral", CLASS];

impl RuleCheck for ReturnCountCheck {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let mut found = Vec::new();
        for visit in of_kind(root, &[FUNCTION]) {
            let count = count_returns(visit.node, false);
            if count > self.max && !is_equals(visit.node) {
                let message = fill(&self.message, count, self.max);
                found.push(RuleMatch::at(visit.node.span, message));
            }
        }
        found
    }
}

fn count_returns(node: &SyntaxNode, in_lambda: bool) -> usize {
    node.children
        .iter()
        .filter(|child| !OWN_BODIES.contains(&child.kind.as_str()))
        .map(|child| {
            let own = usize::from(child.kind == JUMP && counts_as_return(child, in_lambda));
            own + count_returns(child, in_lambda || child.kind == "functionLiteral")
        })
        .sum()
}

fn counts_as_return(jump: &SyntaxNode, in_lambda: bool) -> bool {
    let text = text(jump);
    text.starts_with("return") && !(in_lambda && text.starts_with("return@"))
}

fn is_equals(function: &SyntaxNode) -> bool {
    function
        .children
        .iter()
        .any(|c| c.kind == "identifier" && text(c) == "equals")
}
