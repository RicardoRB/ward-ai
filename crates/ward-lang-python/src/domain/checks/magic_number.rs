//! Magic numbers: a numeric literal other than -1, 0, 1, 2 and 100 (and their float forms) that
//! is an operand of a comparison or of arithmetic, a call argument or a dict value.
//!
//! Left alone: the value of a module or class constant (`TIMEOUT = 30 * 60`), parameter and
//! lambda defaults, decorator arguments, subscripts and slices (`x[3]`, `Literal[3]`), the radix
//! of `int(...)`, operands of bitwise operators, `sys.version_info` comparisons, `__hash__`, test
//! files (`tests/`, `test_*.py`, `*_test.py`, `conftest.py`) and test functions and classes.
use super::helpers::{bare_name, is_token};
use super::support::Hit;
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::{Sources, Visit, text, visits};

const IGNORED: [f64; 5] = [-1.0, 0.0, 1.0, 2.0, 100.0];
const ARITHMETIC: [&str; 7] = ["+", "-", "*", "/", "//", "%", "**"];
const AUGMENTED: [&str; 7] = ["+=", "-=", "*=", "/=", "//=", "%=", "**="];
const VERSION_READERS: [&str; 2] = ["sys.version_info", "version_info"];
/// Keywords that declare the size of a stored field (`Column(String(length=128))`,
/// `CharField(max_length=36)`); their value is the declaration, not a magic number.
const SIZE_KEYWORDS: [&str; 5] = ["length", "max_length", "min_length", "max_digits", "decimal_places"];
const RADIX_CALLEE: &str = "int";

/// What the climb from a number to the node that gives it a role decides.
enum Step {
    /// The number is the whole of this node: look at its parent.
    Up,
    /// The number is a magic number in the role this node gives it.
    Report,
    /// The role of the number is not one that is reported.
    Exempt,
}

/// Each magic number of the file.
#[must_use]
pub fn magic_number(root: &SyntaxNode, unit: &SourceUnit) -> Vec<Hit> {
    if in_test_file(unit.path()) {
        return Vec::new();
    }
    visits(root, &|kind| kind == "NUMBER")
        .iter()
        .filter_map(hit)
        .collect()
}

fn in_test_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    name == "conftest.py" || !Sources::Main.admits(path)
}

fn hit(visit: &Visit<'_>) -> Option<Hit> {
    if exempt_scope(visit) {
        return None;
    }
    let (negative, role) = climb(visit);
    if !matches!(role, Step::Report) {
        return None;
    }
    let written = text(visit.node);
    if ignored(&written, negative.is_some()) {
        return None;
    }
    Some(match negative {
        Some(unary) => Hit::with(unary.span, format!("-{written}")),
        None => Hit::with(visit.node.span, written),
    })
}

/// The unary minus that applies to the number, and the role of the number.
fn climb<'t>(visit: &Visit<'t>) -> (Option<&'t SyntaxNode>, Step) {
    let mut negative = None;
    let mut child = visit.node;
    for parent in visit.ancestors.iter().rev().copied() {
        match step(parent, child) {
            Step::Up => {
                if is_minus(parent) {
                    negative = Some(parent);
                }
                child = parent;
            }
            decided => return (negative, decided),
        }
    }
    (negative, Step::Exempt)
}

fn is_minus(node: &SyntaxNode) -> bool {
    node.kind == "expr" && node.children.len() == 2 && is_token(&node.children[0], "-")
}

fn step(parent: &SyntaxNode, child: &SyntaxNode) -> Step {
    match parent.kind.as_str() {
        "atom" | "testlist_star_expr" | "testlist" | "test" | "or_test" | "and_test"
        | "not_test" | "namedexpr_test" | "testlist_comp" | "arglist" | "star_expr" => Step::Up,
        "argument" => argument_step(parent, child),
        "expr" => expression_step(parent),
        "comparison" => comparison_step(parent),
        "atom_expr" => receiver_step(parent, child),
        "trailer" => trailer_step(parent),
        "dictorsetmaker" => dictionary_step(parent, child),
        "expr_stmt" => assignment_step(parent, child),
        _ => Step::Exempt,
    }
}

/// The value of a size keyword (`max_length=36`) is exempt; any other argument is transparent.
fn argument_step(argument: &SyntaxNode, child: &SyntaxNode) -> Step {
    let parts = &argument.children;
    let keyword = match parts.as_slice() {
        [name, equals, value] if is_token(equals, "=") && std::ptr::eq(value, child) => text(name),
        _ => return Step::Up,
    };
    if SIZE_KEYWORDS.contains(&keyword.as_str()) { Step::Exempt } else { Step::Up }
}

fn expression_step(expression: &SyntaxNode) -> Step {
    match expression.children.as_slice() {
        [_] => Step::Up,
        [sign, _] if is_token(sign, "-") || is_token(sign, "+") || is_token(sign, "~") => Step::Up,
        [_, operator, _] if ARITHMETIC.iter().any(|op| is_token(operator, op)) => Step::Report,
        _ => Step::Exempt,
    }
}

fn comparison_step(comparison: &SyntaxNode) -> Step {
    if !comparison.children.iter().any(|part| part.kind == "comp_op") {
        return Step::Up;
    }
    let reads_version = comparison
        .children
        .iter()
        .filter(|part| part.kind != "comp_op")
        .any(|operand| {
            let spelled = text(operand);
            VERSION_READERS.iter().any(|reader| spelled.starts_with(reader))
        });
    if reads_version || arity_check(comparison) { Step::Exempt } else { Step::Report }
}

/// `len(t) == 3`: a single digit compared with the length of a value checks the arity of a tuple
/// or a sequence form, and a name would add nothing; a larger limit (`len(email) > 320`) is
/// reported.
fn arity_check(comparison: &SyntaxNode) -> bool {
    let [left, operator, right] = comparison.children.as_slice() else {
        return false;
    };
    let ordering = ["==", "!=", "<", "<=", ">", ">="].contains(&text(operator).trim());
    ordering && ((length_call(left) && single_digit(right)) || (length_call(right) && single_digit(left)))
}

fn length_call(operand: &SyntaxNode) -> bool {
    let chain = only_child(operand);
    chain.kind == "atom_expr"
        && chain.children.len() == 2
        && text(&chain.children[0]) == "len"
        && is_call(&chain.children[1])
}

fn single_digit(operand: &SyntaxNode) -> bool {
    let leaf = only_child(operand);
    leaf.kind == "NUMBER" && text(leaf).len() == 1
}

/// The node under a chain of wrappers that each hold one child.
fn only_child(node: &SyntaxNode) -> &SyntaxNode {
    let mut current = node;
    while let [child] = current.children.as_slice() {
        current = child;
    }
    current
}

/// A number that starts a chain (`5 .real`) is a receiver; one inside a call's parentheses is an
/// argument, reported unless the call is `int(...)`.
fn receiver_step(chain: &SyntaxNode, child: &SyntaxNode) -> Step {
    let Some(index) = chain.children.iter().position(|part| std::ptr::eq(part, child)) else {
        return Step::Exempt;
    };
    if index == 0 {
        return if chain.children.len() == 1 { Step::Up } else { Step::Exempt };
    }
    if !is_call(child) {
        return Step::Exempt;
    }
    let callee: String = chain.children[..index].iter().map(text).collect();
    if callee == RADIX_CALLEE { Step::Exempt } else { Step::Report }
}

fn is_call(trailer: &SyntaxNode) -> bool {
    trailer.kind == "trailer" && trailer.children.first().is_some_and(|open| is_token(open, "("))
}

fn trailer_step(trailer: &SyntaxNode) -> Step {
    if is_call(trailer) { Step::Up } else { Step::Exempt }
}

/// A dict value is reported, a dict key is not, and a set element takes the role of the set.
fn dictionary_step(maker: &SyntaxNode, child: &SyntaxNode) -> Step {
    let parts = &maker.children;
    let Some(index) = parts.iter().position(|part| std::ptr::eq(part, child)) else {
        return Step::Exempt;
    };
    if index > 0 && is_token(&parts[index - 1], ":") {
        Step::Report
    } else if parts.get(index + 1).is_some_and(|next| is_token(next, ":")) {
        Step::Exempt
    } else {
        Step::Up
    }
}

/// Only the right side of an arithmetic augmented assignment (`total += 30`) is a role.
fn assignment_step(statement: &SyntaxNode, child: &SyntaxNode) -> Step {
    let Some(operator) = statement.children.iter().find(|part| part.kind == "augassign") else {
        return Step::Exempt;
    };
    let on_right = !std::ptr::eq(child, &statement.children[0]) && !std::ptr::eq(child, operator);
    let arithmetic = AUGMENTED.iter().any(|op| text(operator) == *op);
    if on_right && arithmetic { Step::Report } else { Step::Exempt }
}

/// Whether the number sits where no number is reported, whatever its role: a decorator, a default
/// or annotation of a parameter, `__hash__`, a test, or the value of a constant.
fn exempt_scope(visit: &Visit<'_>) -> bool {
    visit.ancestors.iter().enumerate().any(|(index, ancestor)| match ancestor.kind.as_str() {
        "decorator" | "parameters" | "varargslist" | "typedargslist" => true,
        "funcdef" => exempt_function(ancestor),
        "classdef" => test_class(&definition_name(ancestor)),
        "expr_stmt" => constant_value(visit, index),
        _ => false,
    })
}

fn definition_name(definition: &SyntaxNode) -> String {
    definition.children.get(1).map(text).unwrap_or_default()
}

fn exempt_function(function: &SyntaxNode) -> bool {
    let name = definition_name(function);
    name == "__hash__" || test_function(&name)
}

fn test_function(name: &str) -> bool {
    name.strip_prefix("test")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('_') || rest.starts_with(char::is_uppercase))
}

fn test_class(name: &str) -> bool {
    let prefixed = name
        .strip_prefix("Test")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(|c: char| !c.is_lowercase()));
    prefixed || ["Test", "Tests", "TestCase"].iter().any(|suffix| name.ends_with(suffix))
}

/// Whether the number is in the value of `NAME = ...` or `NAME: T = ...` that is a class attribute
/// (any name), or a module-level constant whose name is written in capitals.
fn constant_value(visit: &Visit<'_>, index: usize) -> bool {
    let statement = visit.ancestors[index];
    let below = visit.ancestors.get(index + 1).copied().unwrap_or(visit.node);
    let Some(target) = statement.children.first() else {
        return false;
    };
    if std::ptr::eq(below, target) {
        return false;
    }
    let owner = visit.ancestors[..index]
        .iter()
        .rev()
        .find(|node| node.kind == "funcdef" || node.kind == "classdef");
    match owner {
        Some(node) => node.kind == "classdef",
        None => bare_name(target).is_some_and(|name| capitals(&name)),
    }
}

fn capitals(name: &str) -> bool {
    name.chars().any(|c| c.is_ascii_uppercase())
        && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn ignored(literal: &str, negative: bool) -> bool {
    let Some(magnitude) = value(literal) else {
        return false;
    };
    let signed = if negative { -magnitude } else { magnitude };
    IGNORED.iter().any(|allowed| (signed - allowed).abs() < f64::EPSILON)
}

/// The value of a Python number literal, `None` for an imaginary number or one too large to know.
fn value(literal: &str) -> Option<f64> {
    let digits = literal.replace('_', "").to_ascii_lowercase();
    if digits.ends_with('j') {
        return None;
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(rest) = digits.strip_prefix(prefix) {
            let whole = u32::from_str_radix(rest, radix).ok()?;
            return Some(f64::from(whole));
        }
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ward_analysis_api::domain::ir::AnalysisLanguage;
    use ward_frontend::infrastructure::python::PythonFrontend;

    fn found_in(path: &str, source: &str) -> Vec<String> {
        let tree = PythonFrontend::shape_text(source).expect("the snippet parses");
        let unit = SourceUnit::new(path, AnalysisLanguage::Python, source).expect("a unit");
        magic_number(&tree, &unit).into_iter().map(|hit| hit.value).collect()
    }

    fn found(source: &str) -> Vec<String> {
        found_in("module.py", source)
    }

    #[test]
    fn reports_call_arguments_positional_and_keyword() {
        assert_eq!(found("client.create(budget_tokens=4000)\nsleep(30)\n"), ["4000", "30"]);
    }

    #[test]
    fn reports_dict_values_but_not_keys() {
        assert_eq!(found("table = {200: 'ok', 'limit': 8}\n"), ["8"]);
    }

    #[test]
    fn reports_arithmetic_and_augmented_assignment() {
        assert_eq!(found("a = x * 60 + 3.5\nx += 9\ny //= 7\n"), ["60", "3.5", "9", "7"]);
        assert_eq!(found("m = x & 0xFF\nn = 1 << 12\nk |= 64\n"), Vec::<String>::new());
    }

    #[test]
    fn reports_comparisons() {
        assert_eq!(found("ok = size > 10 or size == 2 or size < 100\n"), ["10"]);
        assert_eq!(found("ok = code in (200, 404)\n"), ["200", "404"]);
    }

    #[test]
    fn leaves_arity_checks_of_a_length_alone_but_not_larger_limits() {
        assert_eq!(found("if len(rv) == 3:\n    pass\nok = 4 > len(t)\n"), Vec::<String>::new());
        assert_eq!(found("ok = len(email) > 320\nbig = len(t) == 3 * k\n"), ["320", "3"]);
    }

    #[test]
    fn a_negative_number_is_reported_once_with_its_sign() {
        assert_eq!(found("f(-5)\nf(-1)\nx = y * -7\n"), ["-5", "-7"]);
    }

    #[test]
    fn ignores_the_allowed_values_in_every_spelling() {
        assert_eq!(found("f(0, 1, 2, 100, 0.0, 1.0, 2.0, 100.0, 0x1, 1_0_0, -1, -1.0)\n"), Vec::<String>::new());
        assert_eq!(found("f(0x10, 1e3, 0b101, 2j, -2)\n"), ["0x10", "1e3", "0b101", "2j", "-2"]);
    }

    #[test]
    fn leaves_the_value_of_a_constant_alone() {
        let source = "MAX = 5\nTIMEOUT = 30 * 60\nLIMIT: int = 10 + 1\n_CAP = f(9)\nclass A:\n    SIZE = 4 * 8\n    other = f(3)\n";
        assert_eq!(found(source), Vec::<String>::new());
        assert_eq!(found("limit = f(5)\n"), ["5"]);
        assert_eq!(found("def f():\n    MAX = g(5)\n    return MAX\n"), ["5"]);
        assert_eq!(found("limit = 5 * 4\n"), ["5", "4"]);
    }

    #[test]
    fn leaves_class_attribute_values_alone_but_not_method_locals() {
        assert_eq!(found("class M:\n    x = foo(5)\n    y: int = Field(None, ge=7)\n"), Vec::<String>::new());
        assert_eq!(found("class M:\n    def f(self):\n        x = foo(5)\n"), ["5"]);
        assert_eq!(found("def f():\n    class M:\n        x = foo(5)\n"), Vec::<String>::new());
    }

    #[test]
    fn leaves_size_keywords_alone_but_not_other_keywords() {
        assert_eq!(found("c = Col(String(length=128), max_length=36, decimal_places=2, max_digits=9)\n"), Vec::<String>::new());
        assert_eq!(found("f(budget_tokens=4000, timeout=3, per_page=50, status=409, port=4000)\n"), ["4000", "3", "50", "409", "4000"]);
    }

    #[test]
    fn leaves_defaults_decorators_and_hash_alone() {
        let source = "def f(a=10, *, b=20): pass\nc = lambda q=30: q\n@lru_cache(maxsize=128)\ndef g(): pass\nclass K:\n    def __hash__(self):\n        return hash(self.a) * 31\n";
        assert_eq!(found(source), Vec::<String>::new());
    }

    #[test]
    fn leaves_subscripts_slices_and_literal_types_alone() {
        assert_eq!(found("a = x[3]\nb = s[:10]\nc: Literal[7] = y\n"), Vec::<String>::new());
    }

    #[test]
    fn leaves_the_radix_and_version_checks_alone() {
        assert_eq!(found("n = int(s, 16)\nok = sys.version_info >= (3, 10)\n"), Vec::<String>::new());
        assert_eq!(found("n = float(s, 16)\n"), ["16"]);
    }

    #[test]
    fn leaves_test_code_alone() {
        let source = "def test_it():\n    assert f(7) == 9\n";
        assert_eq!(found(source), Vec::<String>::new());
        assert_eq!(found("def testCase():\n    f(7)\n"), Vec::<String>::new());
        assert_eq!(found("class TestThing:\n    def check(self):\n        f(7)\n"), Vec::<String>::new());
        assert_eq!(found("def tester():\n    f(7)\n"), ["7"]);
        for path in ["tests/util.py", "pkg/test/util.py", "test_util.py", "util_test.py", "pkg/conftest.py"] {
            assert_eq!(found_in(path, "f(7)\n"), Vec::<String>::new(), "{path}");
        }
        assert_eq!(found_in("pkg/contest.py", "f(7)\n"), ["7"]);
    }

    #[test]
    fn leaves_strings_and_comments_alone() {
        assert_eq!(found("# f(7)\ns = 'f(7) > 9'\n"), Vec::<String>::new());
    }
}
