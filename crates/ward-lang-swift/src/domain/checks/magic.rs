//! `swift-no-magic-numbers`, as `SwiftNoMagicNumbersCheck` finds it with `SwiftMagicNumberScan`:
//! a number literal other than 0, 1, 100 and the configured ones, outside test classes and suites,
//! enum raw values, compilation conditions, `#Preview`, tuples of literals, the value of an
//! initializer or default argument, a shift operand and a color component.
use super::trees::{attribute_name, child, compact, descendants, text_of, token};
use std::collections::{BTreeSet, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, SyntaxNode};
use ward_analysis_engine::domain::check::RuleCheck;
use ward_analysis_engine::domain::rule::RuleMatch;

const BUILT_IN: [f64; 3] = [0.0, 1.0, 100.0];
const BUILT_IN_TEST_PARENTS: [&str; 2] = ["QuickSpec", "XCTestCase"];
const UI_COLOR_LABELS: [&str; 13] = [
    "white",
    "alpha",
    "red",
    "displayP3Red",
    "green",
    "blue",
    "hue",
    "saturation",
    "brightness",
    "cgColor",
    "ciColor",
    "resource",
    "patternImage",
];
const CALL_DEPTH: usize = 4;

/// The check of the rule.
pub struct NoMagicNumbers {
    allowed: HashSet<u64>,
    test_parents: BTreeSet<String>,
    message: String,
}

impl NoMagicNumbers {
    /// A check that also allows `ignore` and treats classes inheriting `test_parents` as tests.
    #[must_use]
    pub fn new(ignore: &[f64], test_parents: BTreeSet<String>, message: String) -> Self {
        let allowed = BUILT_IN.iter().chain(ignore).map(|number| number.to_bits()).collect();
        let mut parents: BTreeSet<String> = BUILT_IN_TEST_PARENTS.iter().map(|name| (*name).to_owned()).collect();
        parents.extend(test_parents);
        Self { allowed, test_parents: parents, message }
    }
}

impl RuleCheck for NoMagicNumbers {
    fn matches(&self, root: &SyntaxNode, _unit: &SourceUnit) -> Vec<RuleMatch> {
        let test_classes = descendants(root, "class_declaration")
            .into_iter()
            .filter(|class| inherited_types(class).iter().any(|type_| matches!(&path_of(type_)[..], [name] if self.test_parents.contains(name))))
            .map(class_name)
            .collect();
        let mut scan = Scan { check: self, test_classes, path: Vec::new(), found: Vec::new() };
        scan.walk(root);
        scan.found
    }
}

struct Scan<'a, 'n> {
    check: &'a NoMagicNumbers,
    test_classes: HashSet<String>,
    path: Vec<&'n SyntaxNode>,
    found: Vec<RuleMatch>,
}

impl<'n> Scan<'_, 'n> {
    fn walk(&mut self, node: &'n SyntaxNode) {
        if self.skipped(node) {
            return;
        }
        self.path.push(node);
        match node.kind.as_str() {
            "expression" => self.expression(node),
            "numeric_literal" => self.report(node, false),
            _ => node.children.iter().for_each(|child| self.walk(child)),
        }
        self.path.pop();
    }

    fn skipped(&self, node: &SyntaxNode) -> bool {
        match node.kind.as_str() {
            "class_declaration" => self.test_classes.contains(&class_name(node)) || is_suite(node),
            "struct_declaration" | "enum_declaration" => is_suite(node),
            "extension_declaration" => type_child(node).is_some_and(|type_| self.test_classes.contains(&compact(type_))),
            "function_declaration" => has_attribute(node, "Test"),
            "pattern_initializer" => is_literal_tuple(node),
            "raw_value_assignment" | "compilation_condition" => true,
            "postfix_expression" => is_preview(node),
            _ => false,
        }
    }

    fn expression(&mut self, node: &'n SyntaxNode) {
        let shape = Shape::of(node);
        let fold = Fold::new(&shape.operators);
        for (index, operand) in shape.operands.iter().enumerate() {
            match operand.literal {
                None => self.walk(operand.node),
                Some(literal) => {
                    let exempt = self.exempt(operand, index, &shape, &fold);
                    self.report(literal, exempt);
                }
            }
        }
        shape.conditionals.iter().for_each(|conditional| self.walk(conditional));
    }

    fn exempt(&self, operand: &Operand<'_>, index: usize, shape: &Shape<'_>, fold: &Fold<'_>) -> bool {
        let single = shape.operands.len() == 1;
        let operator = fold.operator_of(index);
        let at_root = fold.belongs_to_root(index);
        self.initializer_value(operand, single, operator, at_root)
            || (operand.wrappers == 0 && at_root && matches!(operator, Some("<<" | ">>")) && !self.is_kind(1, "conditional_operator"))
            || (single && operand.wrappers == 0 && self.is_color_component())
    }

    fn initializer_value(&self, operand: &Operand<'_>, single: bool, operator: Option<&str>, at_root: bool) -> bool {
        if !self.is_kind(1, "initializer") && !self.is_kind(1, "default_argument_clause") {
            return false;
        }
        if single {
            return operand.wrappers <= 1;
        }
        operand.wrappers == 0 && at_root && matches!(operator, Some("..." | "..<"))
    }

    fn is_kind(&self, up: usize, kind: &str) -> bool {
        self.path.len() > up && self.path[self.path.len() - 1 - up].kind == kind
    }

    fn ancestor(&self, up: usize) -> &'n SyntaxNode {
        self.path[self.path.len().saturating_sub(1 + up).min(self.path.len() - 1)]
    }

    fn is_color_component(&self) -> bool {
        let ui_color = self.is_kind(1, "function_call_argument")
            && self.is_kind(CALL_DEPTH, "postfix_expression")
            && UI_COLOR_LABELS.contains(&child(self.ancestor(1), "label_identifier").map(compact).unwrap_or_default().as_str())
            && self.ancestor(CALL_DEPTH).children.first().is_some_and(|callee| matches!(compact(callee).as_str(), "UIColor" | "UIColor.init"));
        let literal = self.is_kind(1, "playground_literal") && self.ancestor(1).children.first().is_some_and(|first| compact(first) == "#colorLiteral");
        ui_color || literal
    }

    fn report(&mut self, literal: &SyntaxNode, exempt: bool) {
        let text = literal.children.last().map(compact).unwrap_or_default();
        if !exempt && value(&text.replace('_', "").to_lowercase()).is_some_and(|number| !self.check.allowed.contains(&number.to_bits())) {
            self.found.push(RuleMatch::at(literal.span, self.check.message.replace("{value}", &text)));
        }
    }
}

/// The value of a Swift number literal as Java's `Double.valueOf` reads it; none for binary,
/// octal or unreadable text.
fn value(text: &str) -> Option<f64> {
    if let Some(hex) = text.strip_prefix("0x") {
        return if hex.contains('p') { hex_float(hex) } else { u64::from_str_radix(hex, HEX_RADIX).ok().map(|n| n as f64) };
    }
    if text.starts_with("0b") || text.starts_with("0o") {
        return None;
    }
    text.parse().ok()
}

/// A hexadecimal float such as `1.8p1` (after `0x`).
fn hex_float(text: &str) -> Option<f64> {
    let (mantissa, exponent) = text.split_once('p')?;
    let exponent: i32 = exponent.parse().ok()?;
    let (whole, fraction) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if whole.is_empty() && fraction.is_empty() {
        return None;
    }
    let digits = format!("{whole}{fraction}");
    let significand = u64::from_str_radix(&digits, HEX_RADIX).ok()? as f64;
    let shift = i32::try_from(fraction.len()).ok()?.checked_mul(BITS_PER_HEX_DIGIT)?;
    Some(significand * 2.0_f64.powi(exponent - shift))
}

struct Operand<'n> {
    node: &'n SyntaxNode,
    literal: Option<&'n SyntaxNode>,
    wrappers: usize,
}

/// The operands, operators and ternaries of one expression (`SwiftExpressionShape`).
struct Shape<'n> {
    operands: Vec<Operand<'n>>,
    operators: Vec<String>,
    conditionals: Vec<&'n SyntaxNode>,
}

impl<'n> Shape<'n> {
    fn of(expression: &'n SyntaxNode) -> Self {
        let mut shape = Shape { operands: Vec::new(), operators: Vec::new(), conditionals: Vec::new() };
        for part in &expression.children {
            match part.kind.as_str() {
                "prefix_expression" => shape.operands.push(operand(part)),
                "binary_expressions" => part.children.iter().filter(|b| b.kind == "binary_expression").for_each(|binary| shape.binary(binary)),
                _ => {}
            }
        }
        shape
    }

    fn binary(&mut self, binary: &'n SyntaxNode) {
        let Some(prefix) = child(binary, "prefix_expression") else {
            return;
        };
        let conditional = child(binary, "conditional_operator");
        let operator = if conditional.is_some() {
            "?:".to_owned()
        } else if child(binary, "assignment_operator").is_some() {
            "=".to_owned()
        } else {
            child(binary, "binary_operator").map(compact).unwrap_or_default()
        };
        self.operators.push(operator);
        self.operands.push(operand(prefix));
        self.conditionals.extend(conditional);
    }
}

fn operand(prefix: &SyntaxNode) -> Operand<'_> {
    match &prefix.children[..] {
        [operator, inner] if operator.kind == "prefix_operator" => postfix(prefix, inner, 1),
        [inner] => postfix(prefix, inner, 0),
        _ => Operand { node: prefix, literal: None, wrappers: 0 },
    }
}

fn postfix<'n>(whole: &'n SyntaxNode, node: &'n SyntaxNode, wraps: usize) -> Operand<'n> {
    if let [inner, operator] = &node.children[..]
        && node.kind == "postfix_expression"
        && operator.kind == "postfix_operator"
    {
        return postfix(whole, inner, wraps + 1);
    }
    let mut current = node;
    while matches!(current.kind.as_str(), "primary_expression" | "literal_expression" | "literal" | "postfix_expression")
        && let [only] = &current.children[..]
    {
        current = only;
    }
    if current.kind != "numeric_literal" {
        return Operand { node: whole, literal: None, wrappers: 0 };
    }
    let negated = usize::from(child(current, "negate_prefix_operator").is_some());
    Operand { node: whole, literal: Some(current), wrappers: wraps + negated }
}

/// Which operator applies each operand once precedence folds the flat list (`SwiftOperatorFold`).
struct Fold<'a> {
    operators: &'a [String],
    parents: Vec<Option<usize>>,
    root: usize,
}

const ASSIGNMENT: u8 = 1;
const TERNARY: u8 = 2;
const DEFAULT_LEVEL: u8 = 11;
// The precedence levels of Swift's infix operators, from loosest to tightest.
const DISJUNCTION: u8 = 3;
const CONJUNCTION: u8 = 4;
const COMPARISON: u8 = 5;
const NIL_COALESCING: u8 = 6;
const RANGE: u8 = 7;
const ADDITION: u8 = 8;
const MULTIPLICATION: u8 = 9;
const HEX_RADIX: u32 = 16;
const BITS_PER_HEX_DIGIT: i32 = 4;

impl<'a> Fold<'a> {
    fn new(operators: &'a [String]) -> Self {
        let operands = operators.len() + 1;
        let mut fold = Fold { operators, parents: vec![None; 2 * operands - 1], root: 0 };
        let mut output = vec![0];
        let mut pending: Vec<usize> = Vec::new();
        for index in 0..operators.len() {
            while pending.last().is_some_and(|earlier| fold.binds(*earlier, index)) {
                fold.reduce(&mut output, &mut pending, operands);
            }
            pending.push(index);
            output.push(index + 1);
        }
        while !pending.is_empty() {
            fold.reduce(&mut output, &mut pending, operands);
        }
        fold.root = output.last().copied().unwrap_or(0);
        fold
    }

    fn binds(&self, earlier: usize, later: usize) -> bool {
        let (before, after) = (level(&self.operators[earlier]), level(&self.operators[later]));
        before > after || (before == after && !matches!(self.operators[later].as_str(), "??" | "?:" | "="))
    }

    fn reduce(&mut self, output: &mut Vec<usize>, pending: &mut Vec<usize>, count: usize) {
        let (Some(index), Some(right), Some(left)) = (pending.pop(), output.pop(), output.pop()) else {
            return;
        };
        let operator = count + index;
        self.parents[left] = Some(operator);
        self.parents[right] = Some(operator);
        output.push(operator);
    }

    fn operator_of(&self, index: usize) -> Option<&str> {
        self.parents[index].map(|parent| self.operators[parent - (self.operators.len() + 1)].as_str())
    }

    fn belongs_to_root(&self, index: usize) -> bool {
        self.parents[index] == Some(self.root)
    }
}

fn level(operator: &str) -> u8 {
    match operator {
        "?:" => TERNARY,
        "||" => DISJUNCTION,
        "&&" => CONJUNCTION,
        "<" | "<=" | ">" | ">=" | "==" | "!=" | "===" | "!==" | "~=" => COMPARISON,
        "??" => NIL_COALESCING,
        "..." | "..<" => RANGE,
        "+" | "-" | "&+" | "&-" | "|" | "^" => ADDITION,
        "*" | "/" | "%" | "&" | "&*" => MULTIPLICATION,
        "<<" | ">>" | "&<<" | "&>>" => 10,
        _ if operator.ends_with('=') && !operator.starts_with('=') => ASSIGNMENT,
        _ => DEFAULT_LEVEL,
    }
}

fn class_name(class: &SyntaxNode) -> String {
    child(class, "class_name").map(compact).unwrap_or_default()
}

fn type_child(node: &SyntaxNode) -> Option<&SyntaxNode> {
    node.children.iter().find(|c| matches!(c.kind.as_str(), "type_identifier" | "type_" | "array_type"))
}

fn inherited_types(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut types = Vec::new();
    for clause in node.children.iter().filter(|c| c.kind == "type_inheritance_clause") {
        collect_identifiers(clause, &mut types);
    }
    types
}

fn collect_identifiers<'n>(node: &'n SyntaxNode, types: &mut Vec<&'n SyntaxNode>) {
    for child in &node.children {
        if child.kind == "type_identifier" {
            types.push(child);
        } else {
            collect_identifiers(child, types);
        }
    }
}

/// The names of a dotted type, outermost first (`SwiftNodes.pathOf`).
fn path_of(identifier: &SyntaxNode) -> Vec<String> {
    let mut path = Vec::new();
    let mut current = Some(identifier);
    while let Some(node) = current {
        let Some(name) = child(node, "type_name") else {
            return Vec::new();
        };
        path.push(text_of(name));
        current = child(node, "type_identifier");
    }
    path
}

/// A `@Suite` type or one with a `@Test` function of its own (`SwiftTestSuites.isSuite`).
fn is_suite(node: &SyntaxNode) -> bool {
    has_attribute(node, "Suite") || own_functions(node).into_iter().any(|function| has_attribute(function, "Test"))
}

fn own_functions(node: &SyntaxNode) -> Vec<&SyntaxNode> {
    let mut out = Vec::new();
    node.children.iter().for_each(|child| collect_functions(child, &mut out));
    out
}

fn collect_functions<'n>(node: &'n SyntaxNode, out: &mut Vec<&'n SyntaxNode>) {
    if node.kind == "function_declaration" {
        out.push(node);
    } else if !matches!(node.kind.as_str(), "class_declaration" | "struct_declaration" | "enum_declaration" | "extension_declaration") {
        node.children.iter().for_each(|child| collect_functions(child, out));
    }
}

fn has_attribute(declaration: &SyntaxNode, name: &str) -> bool {
    let owner = child(declaration, "function_head").unwrap_or(declaration);
    child(owner, "attributes").is_some_and(|attributes| {
        descendants(attributes, "attribute").iter().any(|attribute| child(attribute, "attribute_name").is_some_and(|found| attribute_name(found) == name))
    })
}

/// A binding whose value is a tuple of plain literals (`SwiftMagicNumberSkips.isLiteralTuple`).
fn is_literal_tuple(binding: &SyntaxNode) -> bool {
    let value = child(binding, "initializer").and_then(|initializer| child(initializer, "expression"));
    let tuple = value.and_then(|value| descend(value, "tuple_expression"));
    tuple.is_some_and(|tuple| descendants(tuple, "tuple_element").iter().all(|element| is_plain_literal(element)))
}

fn is_plain_literal(element: &SyntaxNode) -> bool {
    let plain = |kind: &str| matches!(kind, "numeric_literal" | "string_literal" | "boolean_literal");
    let Some(mut literal) = child(element, "expression") else {
        return false;
    };
    while let [only] = &literal.children[..]
        && !plain(&literal.kind)
    {
        literal = only;
    }
    plain(&literal.kind) && (literal.kind != "numeric_literal" || literal.children.len() == 1)
}

fn descend<'n>(node: &'n SyntaxNode, kind: &str) -> Option<&'n SyntaxNode> {
    let mut current = node;
    while let [only] = &current.children[..]
        && current.kind != kind
    {
        current = only;
    }
    (current.kind == kind).then_some(current)
}

/// A `#Preview` macro expression (`SwiftMagicNumberSkips.isPreview`).
fn is_preview(node: &SyntaxNode) -> bool {
    let mut current = node;
    while current.kind == "postfix_expression"
        && let Some(first) = current.children.first()
    {
        current = first;
    }
    matches!(&current.children[..], [hash, name, ..] if current.kind == "primary_expression" && token(hash) == Some("#") && compact(name) == "Preview")
}

#[cfg(test)]
mod tests {
    use super::{Fold, value};

    #[test]
    fn literals_read_like_java_doubles() {
        assert_eq!(value("42"), Some(42.0));
        assert_eq!(value("0xff"), Some(255.0));
        assert_eq!(value("0x1.8p1"), Some(3.0));
        assert_eq!(value("1e3"), Some(1000.0));
        assert_eq!(value("0b101"), None);
        assert_eq!(value("0o7"), None);
    }

    #[test]
    fn the_fold_applies_precedence_and_right_association() {
        let operators: Vec<String> = ["+", "*"].map(str::to_owned).to_vec();
        let fold = Fold::new(&operators);
        assert_eq!((fold.operator_of(0), fold.operator_of(1), fold.operator_of(2)), (Some("+"), Some("*"), Some("*")));
        assert!(fold.belongs_to_root(0) && !fold.belongs_to_root(1));
        let none = Fold::new(&[]);
        assert!(none.operator_of(0).is_none() && !none.belongs_to_root(0));
    }
}
