//! A public function whose body is long and uses a `bool` parameter only to choose a branch: the function does two
//! things behind one flag, and a caller reads `f(x, true)` without knowing what `true` selects.
//!
//! The parameter counts as a flag when every use of its name in the body is a test: the condition of an `if` or a
//! `while`, the scrutinee of a `match` or the guard of an arm, possibly negated, in parentheses or joined to other tests
//! by `&&` and `||`. Any other use (stored, returned, passed on, compared, formatted, captured by a macro) is a different
//! role for the value and the parameter is left alone.
//!
//! shortcut: a name is matched by its spelling, so a nested closure or `let` that rebinds the name counts as a use of
//! the parameter and keeps it from being reported; a function nested in the body is not read. A file in a folder called
//! `tests` is test code; a file that a `#[cfg(test)] mod x;` declaration names is not recognised here.
use crate::domain::test_code;
use crate::domain::trees::{child, children, name, private_module, public_function, text};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

/// Reports the flag parameters of public functions whose body is longer than `max_lines`.
pub struct BooleanFlagParameterCheck {
    max_lines: usize,
    message: String,
}

impl BooleanFlagParameterCheck {
    /// A check that reports `message` for a body of more than `max_lines` lines.
    #[must_use]
    pub fn boxed(max_lines: usize, message: String) -> Box<dyn RuleCheck> {
        Box::new(Self { max_lines, message })
    }
}

impl RuleCheck for BooleanFlagParameterCheck {
    fn matches(&self, root: &SyntaxNode, unit: &SourceUnit) -> Vec<RuleMatch> {
        if in_tests_folder(unit.path()) {
            return Vec::new();
        }
        let mut spans = Vec::new();
        visit(root, self.max_lines, &mut spans);
        spans.into_iter().map(|span| RuleMatch::at(span, self.message.clone())).collect()
    }
}

fn in_tests_folder(path: &str) -> bool {
    let normal = path.replace('\\', "/");
    let mut parts: Vec<&str> = normal.split('/').collect();
    parts.pop();
    parts.contains(&"tests")
}

/// Collects the flag parameters of the public functions under `node`, leaving out test code.
fn visit(node: &SyntaxNode, max_lines: usize, found: &mut Vec<Span>) {
    let owner = matches!(node.kind.as_str(), "crate" | "inherentImpl" | "module");
    for member in &node.children {
        let item = ["item", "associatedItem"].contains(&member.kind.as_str());
        if item && (test_code::is_test_item(member) || private_module(member)) {
            continue;
        }
        if owner && item && let Some(function) = public_function(member) {
            found.extend(flags_of(function, max_lines));
        }
        visit(member, max_lines, found);
    }
}

/// The bindings of the `bool` parameters that the long body of `function` only tests.
fn flags_of(function: &SyntaxNode, max_lines: usize) -> Vec<Span> {
    let Some(body) = child(function, "blockExpression") else { return Vec::new() };
    if body.span.end_line() - body.span.start_line() < max_lines {
        return Vec::new();
    }
    let parameters = child(function, "functionParameters").into_iter().flat_map(|list| children(list, "functionParam"));
    parameters
        .filter_map(boolean_binding)
        .filter(|(spelled, _)| is_only_tested(body, spelled))
        .map(|(_, binding)| binding.span)
        .collect()
}

/// The name and the binding node of a parameter written `name: bool`.
fn boolean_binding(parameter: &SyntaxNode) -> Option<(String, &SyntaxNode)> {
    let pattern = child(parameter, "functionParamPattern")?;
    if text(child(pattern, "type_")?) != "bool" {
        return None;
    }
    let plain = child(child(child(pattern, "pattern")?, "patternNoTopAlt")?, "patternWithoutRange")?;
    let binding = child(plain, "identifierPattern")?;
    Some((name(child(binding, "identifier")?), binding))
}

/// What the uses of one name in a body add up to.
#[derive(Default)]
struct Uses {
    tests: usize,
    others: usize,
}

fn is_only_tested(body: &SyntaxNode, spelled: &str) -> bool {
    let mut uses = Uses::default();
    walk(body, false, spelled, &mut uses);
    uses.tests > 0 && uses.others == 0
}

/// Counts the uses of `spelled` below `node`; `testing` says the node stands where a condition is read.
fn walk(node: &SyntaxNode, testing: bool, spelled: &str, uses: &mut Uses) {
    match node.kind.as_str() {
        "function_" => return,
        "NON_KEYWORD_IDENTIFIER" if text(node) == spelled => {
            if testing {
                uses.tests += 1;
            } else {
                uses.others += 1;
            }
        }
        "STRING_LITERAL" | "RAW_STRING_LITERAL" if formats_name(&text(node), spelled) => uses.others += 1,
        _ => {}
    }
    let inherits = testing && passes_test(node);
    let slot = condition_slot(node);
    let mut previous: Option<&SyntaxNode> = None;
    for (index, member) in node.children.iter().enumerate() {
        let after_dot = previous.is_some_and(|before| before.kind == "'.'");
        let member_name = after_dot && matches!(member.kind.as_str(), "identifier" | "pathExprSegment");
        if !member_name {
            let tested = inherits || slot == Some(index);
            walk(member, tested, spelled, uses);
        }
        previous = Some(member);
    }
}

/// The index of the child of `node` that is read as a condition: the expression after `if`, `while` or `match`.
fn condition_slot(node: &SyntaxNode) -> Option<usize> {
    let keyword = match node.kind.as_str() {
        "ifExpression" | "matchArmGuard" => "'if'",
        "predicateLoopExpression" => "'while'",
        "matchExpression" => "'match'",
        _ => return None,
    };
    let at = node.children.iter().position(|member| member.kind == keyword)?;
    node.children.get(at + 1).filter(|member| member.kind == "expression").map(|_| at + 1)
}

/// Whether a node read as a condition passes that role to its children: a wrapper of one child, a negation, a
/// `&&` or `||` of two operands, parentheses, or a path of one segment.
fn passes_test(node: &SyntaxNode) -> bool {
    let kinds: Vec<&str> = node.children.iter().map(|member| member.kind.as_str()).collect();
    match node.kind.as_str() {
        "expression" => match kinds.as_slice() {
            [_] | ["'!'", "expression"] | ["'('", "expression", "')'"] => true,
            ["expression", operator, "expression"] => *operator == "'&&'" || *operator == "'||'",
            _ => false,
        },
        "pathExpression" | "pathExprSegment" | "pathIdentSegment" | "identifier" => kinds.len() == 1,
        "pathInExpression" => kinds == ["pathExprSegment"],
        _ => false,
    }
}

/// Whether a string literal prints the name through an inline format argument such as `{name}` or `{name:?}`.
fn formats_name(literal: &str, spelled: &str) -> bool {
    literal.contains(&format!("{{{spelled}}}")) || literal.contains(&format!("{{{spelled}:"))
}
